// AppKit bridge for what Blood's `ui` host leaves out. `ui` owns NSApp, its delegate, the event
// pump and the windows; this file only uses public AppKit hooks around them:
//  - the application delegate is wrapped by a forwarding proxy (open files, reopen, quit);
//  - an NSResponder sits between ui's Metal view and its superview (Edit menu actions);
//  - a local event monitor sees presses `ui` does not report.
// Everything runs on the main thread except the NSURLSession callbacks, which take `g_fetch_lock`.
// Results wait in queues that Blood drains once per loop turn; `wake` ends ui's blocking poll.

#import <AppKit/AppKit.h>
#include <math.h>
#include <os/lock.h>
#include <stdint.h>

// Keep in step with `decode_command` in live.blood.
enum {
    CMD_NEW_FILE = 1, CMD_NEW_TAB, CMD_CLOSE_TAB, CMD_CLOSE_WINDOW, CMD_OPEN_FILE, CMD_SAVE_FILE,
    CMD_SAVE_FILE_AS, CMD_NEXT_TAB, CMD_PREVIOUS_TAB, CMD_TOGGLE_LINE_NUMBERS,
    CMD_TOGGLE_FOOTER_LINE_NUMBER, CMD_TOGGLE_AUTOSAVE, CMD_TOGGLE_THEME, CMD_CHECK_FOR_UPDATES,
    CMD_UNDO, CMD_REDO, CMD_CUT, CMD_COPY, CMD_PASTE, CMD_SELECT_ALL, CMD_QUIT, CMD_REOPEN,
    CMD_SWITCH_TAB_0 = 100,
};

static NSString *const APP_NAME = @"Draft";

static NSMutableArray<NSNumber *> *g_commands;
static NSMutableArray<NSData *> *g_paths;
static NSMutableArray<NSValue *> *g_right_clicks;
// Whether a quit may end the process at once; written and read on the main thread.
static bool g_quit_ready;

static void wake(void) {
    if (!NSApp) return;
    NSEvent *e = [NSEvent otherEventWithType:NSEventTypeApplicationDefined location:NSZeroPoint
                               modifierFlags:0 timestamp:0 windowNumber:0 context:nil
                                     subtype:0 data1:0 data2:0];
    if (e) [NSApp postEvent:e atStart:NO];
}

static void push_command(NSInteger code) {
    if (!g_commands) g_commands = [NSMutableArray array];
    [g_commands addObject:@(code)];
    wake();
}

static NSString *to_string(const uint8_t *p, size_t n) {
    NSString *s = n ? [[NSString alloc] initWithBytes:p length:n encoding:NSUTF8StringEncoding] : @"";
    return s ?: @"";
}

// ---- ui windows ----------------------------------------------------------------------------

static NSView *metal_view_of(NSWindow *w) {
    Class cls = NSClassFromString(@"UiMetalView");
    if (!cls) return nil;
    for (NSView *v in w.contentView.subviews) {
        if ([v isKindOfClass:cls]) return v;
    }
    return nil;
}

static bool is_ui_window(NSWindow *w) {
    return w && ![w isKindOfClass:NSPanel.class] && metal_view_of(w) != nil;
}

static bool is_open(NSWindow *w) { return w.isVisible || w.isMiniaturized || NSApp.isHidden; }

static NSWindow *ui_window(void) {
    if (is_ui_window(NSApp.keyWindow)) return NSApp.keyWindow;
    if (is_ui_window(NSApp.mainWindow)) return NSApp.mainWindow;
    for (NSWindow *w in NSApp.orderedWindows) if (is_ui_window(w) && is_open(w)) return w;
    for (NSWindow *w in NSApp.windows) if (is_ui_window(w) && is_open(w)) return w;
    return nil;
}

// ---- Menu targets --------------------------------------------------------------------------

@interface DraftTarget : NSObject <NSMenuItemValidation>
@end

@implementation DraftTarget
- (void)runCommand:(NSMenuItem *)item { push_command(item.tag); }
- (BOOL)validateMenuItem:(NSMenuItem *)item {
    if (NSApp.modalWindow) return NO;
    switch (item.tag) {
        case CMD_NEW_FILE: case CMD_QUIT: return YES;
        default: return ui_window() != nil;
    }
}
@end

// Edit items keep AppKit's selectors and no target, so text fields in open and save panels answer
// them first. In a ui window the chain starts at the Metal view and reaches this responder. It has
// to come before NSWindow, which claims undo: and redo: for its own undo manager.
@interface DraftEditResponder : NSResponder <NSMenuItemValidation>
@property (nonatomic) CGFloat lightStep;   // native distance between traffic lights
@end

@implementation DraftEditResponder
- (void)undo:(id)sender { (void)sender; push_command(CMD_UNDO); }
- (void)redo:(id)sender { (void)sender; push_command(CMD_REDO); }
- (void)draftRedo:(id)sender { (void)sender; push_command(CMD_REDO); }
- (void)cut:(id)sender { (void)sender; push_command(CMD_CUT); }
- (void)copy:(id)sender { (void)sender; push_command(CMD_COPY); }
- (void)paste:(id)sender { (void)sender; push_command(CMD_PASTE); }
- (void)selectAll:(id)sender { (void)sender; push_command(CMD_SELECT_ALL); }
- (BOOL)validateMenuItem:(NSMenuItem *)item { (void)item; return NSApp.modalWindow == nil; }
@end

static DraftTarget *g_target;
static NSMapTable<NSWindow *, DraftEditResponder *> *g_attached;

// ---- Traffic lights ------------------------------------------------------------------------

static bool g_lights_set;
static CGFloat g_lights_x, g_lights_y;
static bool g_lights_busy;

static void place_traffic_lights(NSWindow *w) {
    if (!g_lights_set || g_lights_busy || !is_ui_window(w)) return;
    // In full screen AppKit hosts the buttons in its own drop-down bar.
    if (w.styleMask & NSWindowStyleMaskFullScreen) return;
    NSButton *close = [w standardWindowButton:NSWindowCloseButton];
    NSButton *mini = [w standardWindowButton:NSWindowMiniaturizeButton];
    NSButton *zoom = [w standardWindowButton:NSWindowZoomButton];
    if (!close.superview || !mini || !zoom) return;
    CGFloat step = [g_attached objectForKey:w].lightStep;
    if (step <= 0) return;
    NSArray<NSButton *> *buttons = @[ close, mini, zoom ];
    g_lights_busy = true;
    for (NSUInteger i = 0; i < buttons.count; i++) {
        NSButton *b = buttons[i];
        NSSize size = b.frame.size;
        NSRect in_window = NSMakeRect(g_lights_x + step * (CGFloat)i,
                                      w.frame.size.height - g_lights_y - size.height, size.width, size.height);
        NSPoint origin = [b.superview convertRect:in_window fromView:nil].origin;
        if (!NSEqualPoints(origin, b.frame.origin)) [b setFrameOrigin:origin];
    }
    g_lights_busy = false;
}

// ---- Window hooks --------------------------------------------------------------------------

@interface DraftHooks : NSObject
@end
static DraftHooks *g_hooks;

static void attach(NSWindow *w) {
    if (!is_ui_window(w)) return;
    NSView *mv = metal_view_of(w);
    if (!g_attached) g_attached = [NSMapTable weakToStrongObjectsMapTable];
    DraftEditResponder *r = [g_attached objectForKey:w];
    if (!r) {
        r = [DraftEditResponder new];
        [g_attached setObject:r forKey:w];
        // Read once: AppKit moves the buttons one at a time, so a later reading may mix layouts.
        r.lightStep = [w standardWindowButton:NSWindowMiniaturizeButton].frame.origin.x -
                      [w standardWindowButton:NSWindowCloseButton].frame.origin.x;
        // AppKit lays the buttons out again on resize, title and edited changes.
        for (NSNumber *kind in @[ @(NSWindowCloseButton), @(NSWindowMiniaturizeButton), @(NSWindowZoomButton) ]) {
            NSButton *b = [w standardWindowButton:(NSWindowButton)kind.unsignedIntegerValue];
            if (!b) continue;
            b.postsFrameChangedNotifications = YES;
            [NSNotificationCenter.defaultCenter addObserver:g_hooks selector:@selector(buttonMoved:)
                                                       name:NSViewFrameDidChangeNotification object:b];
        }
    }
    if (mv.nextResponder != r) {
        r.nextResponder = mv.nextResponder;
        mv.nextResponder = r;
    }
    if (w.firstResponder == w) [w makeFirstResponder:mv];
    place_traffic_lights(w);
}

@implementation DraftHooks
- (void)buttonMoved:(NSNotification *)n { place_traffic_lights(((NSView *)n.object).window); }
- (void)windowChanged:(NSNotification *)n { attach(n.object); }
@end

// ---- Application delegate proxy ------------------------------------------------------------

@interface DraftDelegate : NSObject <NSApplicationDelegate>
@property (nonatomic, strong) id<NSApplicationDelegate> inner;
@end

@implementation DraftDelegate
- (BOOL)respondsToSelector:(SEL)sel {
    return [super respondsToSelector:sel] || [self.inner respondsToSelector:sel];
}
- (id)forwardingTargetForSelector:(SEL)sel { (void)sel; return self.inner; }

- (void)application:(NSApplication *)app openURLs:(NSArray<NSURL *> *)urls {
    (void)app;
    if (!g_paths) g_paths = [NSMutableArray array];
    for (NSURL *u in urls) {
        if (!u.isFileURL || u.path.length == 0) continue;
        NSData *d = [u.path dataUsingEncoding:NSUTF8StringEncoding];
        if (d) [g_paths addObject:d];
    }
    wake();
}
// ui reports a quit from the Dock as an ordinary close request, which Draft must tell apart.
// Draft says when everything is saved; then the quit (a log-out too) goes ahead. Otherwise it is
// handed to Draft as a command. Answering later would block the thread Draft runs on.
- (NSApplicationTerminateReply)applicationShouldTerminate:(NSApplication *)app {
    (void)app;
    if (g_quit_ready && g_commands.count == 0 && g_paths.count == 0) return NSTerminateNow;
    push_command(CMD_QUIT);
    return NSTerminateCancel;
}
- (BOOL)applicationShouldHandleReopen:(NSApplication *)app hasVisibleWindows:(BOOL)visible {
    if (!ui_window()) push_command(CMD_REOPEN);
    if ([self.inner respondsToSelector:_cmd]) return [self.inner applicationShouldHandleReopen:app hasVisibleWindows:visible];
    return YES;
}
- (BOOL)applicationSupportsSecureRestorableState:(NSApplication *)app { (void)app; return YES; }
@end

static DraftDelegate *g_delegate;

// ---- Mouse ---------------------------------------------------------------------------------

static NSEvent *g_last_down;      // the press performWindowDragWithEvent: needs
static bool g_ctrl_click;         // the held press was reported as a right click

static NSEvent *on_mouse(NSEvent *e) {
    NSWindow *w = e.window;
    if (e.type == NSEventTypeLeftMouseUp) {
        g_last_down = nil;
        bool eat = g_ctrl_click;
        g_ctrl_click = false;
        return eat ? nil : e;
    }
    if (e.type == NSEventTypeLeftMouseDragged) return g_ctrl_click ? nil : e;
    g_ctrl_click = false;
    if (NSApp.modalWindow || !is_ui_window(w)) return e;
    NSView *root = w.contentView.superview ?: w.contentView;
    NSPoint at = root.superview ? [root.superview convertPoint:e.locationInWindow fromView:nil] : e.locationInWindow;
    NSView *hit = [root hitTest:at];
    NSView *mv = metal_view_of(w);
    if (e.type == NSEventTypeLeftMouseDown && !(e.modifierFlags & NSEventModifierFlagControl)) {
        g_last_down = hit == mv ? e : nil;
        return e;
    }
    if (hit != mv) return e;
    NSPoint p = [mv convertPoint:e.locationInWindow fromView:nil];   // flipped: top-left origin
    if (!g_right_clicks) g_right_clicks = [NSMutableArray array];
    [g_right_clicks addObject:[NSValue valueWithPoint:p]];
    wake();
    if (e.type == NSEventTypeLeftMouseDown) {
        g_ctrl_click = true;
        if (!w.isKeyWindow) [w makeKeyAndOrderFront:nil];
        return nil;
    }
    return e;
}

// ---- Start-up ------------------------------------------------------------------------------

static id g_monitor;

static void hook_app(void) {
    if (g_monitor || !NSApp) return;
    g_hooks = [DraftHooks new];
    g_delegate = [DraftDelegate new];
    g_delegate.inner = NSApp.delegate;
    NSApp.delegate = g_delegate;
    NSNotificationCenter *nc = NSNotificationCenter.defaultCenter;
    for (NSNotificationName name in @[ NSWindowDidBecomeKeyNotification, NSWindowDidBecomeMainNotification,
                                       NSWindowDidUpdateNotification, NSWindowDidExitFullScreenNotification ]) {
        [nc addObserver:g_hooks selector:@selector(windowChanged:) name:name object:nil];
    }
    NSEventMask mask = NSEventMaskRightMouseDown | NSEventMaskLeftMouseDown |
                       NSEventMaskLeftMouseUp | NSEventMaskLeftMouseDragged;
    g_monitor = [NSEvent addLocalMonitorForEventsMatchingMask:mask handler:^NSEvent *(NSEvent *e) { return on_mouse(e); }];
}

// ui installs its delegate and calls finishLaunching when the first window opens. AppKit posts the
// notification at the start of that call, before it delivers any open-document event.
void draft_bootstrap(void) {
    static bool done;
    if (done || !NSThread.isMainThread) return;
    done = true;
    if (NSApp.delegate) { hook_app(); return; }
    __block id token = [NSNotificationCenter.defaultCenter
        addObserverForName:NSApplicationWillFinishLaunchingNotification object:nil queue:nil
                usingBlock:^(NSNotification *n) {
                    (void)n;
                    [NSNotificationCenter.defaultCenter removeObserver:token];
                    token = nil;
                    hook_app();
                }];
}

// ---- Menus ---------------------------------------------------------------------------------

static NSMenuItem *command_item(NSString *title, NSInteger code, NSString *key, NSEventModifierFlags mods) {
    NSMenuItem *i = [[NSMenuItem alloc] initWithTitle:title action:@selector(runCommand:) keyEquivalent:key];
    i.keyEquivalentModifierMask = mods;
    i.target = g_target;
    i.tag = code;
    return i;
}

static NSMenuItem *hidden(NSMenuItem *i) {
    i.hidden = YES;
    i.allowsKeyEquivalentWhenHidden = YES;
    return i;
}

static NSMenuItem *find_action(NSMenu *m, SEL action) {
    for (NSMenuItem *i in m.itemArray) if (i.action == action) return i;
    return nil;
}

static NSMenuItem *submenu_item(NSMenu *m) {
    NSMenuItem *top = [[NSMenuItem alloc] initWithTitle:m.title action:nil keyEquivalent:@""];
    top.submenu = m;
    return top;
}

uint32_t draft_install_menus(void) {
    static bool done;
    if (done) return 1;
    if (!NSThread.isMainThread || !NSApp.mainMenu) return 0;
    draft_bootstrap();
    hook_app();
    NSMenu *bar = NSApp.mainMenu;
    NSMenuItem *edit_top = nil, *view_top = nil, *window_top = nil;
    for (NSMenuItem *i in bar.itemArray) {
        if ([i.submenu.title isEqualToString:@"Edit"]) edit_top = i;
        if ([i.submenu.title isEqualToString:@"View"]) view_top = i;
        if ([i.submenu.title isEqualToString:@"Window"]) window_top = i;
    }
    if (bar.numberOfItems == 0 || !edit_top || !view_top || !window_top) return 0;
    done = true;
    g_target = [DraftTarget new];
    const NSEventModifierFlags cmd = NSEventModifierFlagCommand, shift = NSEventModifierFlagShift;

    // ui names these after the first window's title.
    NSMenu *app = [bar itemAtIndex:0].submenu;
    app.title = APP_NAME;
    find_action(app, @selector(hide:)).title = [@"Hide " stringByAppendingString:APP_NAME];
    NSMenuItem *quit = app.itemArray.lastObject;
    if ([quit.keyEquivalent isEqualToString:@"q"]) [app removeItem:quit];
    [app addItem:command_item([@"Quit " stringByAppendingString:APP_NAME], CMD_QUIT, @"q", cmd)];
    [app insertItem:command_item(@"Check for Updates", CMD_CHECK_FOR_UPDATES, @"", 0) atIndex:0];
    [app insertItem:NSMenuItem.separatorItem atIndex:1];

    NSMenu *file = [[NSMenu alloc] initWithTitle:@"File"];
    [file addItem:command_item(@"New", CMD_NEW_FILE, @"n", cmd)];
    [file addItem:command_item(@"New Tab", CMD_NEW_TAB, @"t", cmd)];
    [file addItem:command_item(@"Close Tab", CMD_CLOSE_TAB, @"w", cmd)];
    [file addItem:command_item(@"Close Window", CMD_CLOSE_WINDOW, @"W", cmd | shift)];
    [file addItem:command_item(@"Open...", CMD_OPEN_FILE, @"o", cmd)];
    [file addItem:command_item(@"Save", CMD_SAVE_FILE, @"s", cmd)];
    [file addItem:command_item(@"Save As...", CMD_SAVE_FILE_AS, @"S", cmd | shift)];
    [bar insertItem:submenu_item(file) atIndex:1];

    // ui's key dispatch skips its own Edit menu object, so the items move to one it does not know.
    NSMenu *edit = [[NSMenu alloc] initWithTitle:@"Edit"];
    NSMenu *old_edit = edit_top.submenu;
    for (NSMenuItem *i in old_edit.itemArray.copy) {
        [old_edit removeItem:i];
        [edit addItem:i];
    }
    NSMenuItem *redo_y = [[NSMenuItem alloc] initWithTitle:@"Redo" action:@selector(draftRedo:) keyEquivalent:@"y"];
    [edit addItem:hidden(redo_y)];
    edit_top.submenu = edit;

    NSMenu *view = view_top.submenu;
    NSArray<NSMenuItem *> *toggles = @[
        command_item(@"Toggle Line Numbers", CMD_TOGGLE_LINE_NUMBERS, @"", 0),
        command_item(@"Toggle Footer Line Number", CMD_TOGGLE_FOOTER_LINE_NUMBER, @"", 0),
        command_item(@"Toggle Autosave Edits", CMD_TOGGLE_AUTOSAVE, @"", 0),
        command_item(@"Toggle Light/Dark Theme", CMD_TOGGLE_THEME, @"", 0),
        NSMenuItem.separatorItem,
    ];
    for (NSUInteger i = 0; i < toggles.count; i++) [view insertItem:toggles[i] atIndex:(NSInteger)i];

    NSMenu *tabs = [[NSMenu alloc] initWithTitle:@"Tabs"];
    [tabs addItem:command_item(@"Next Tab", CMD_NEXT_TAB, @"]", cmd | shift)];
    [tabs addItem:command_item(@"Previous Tab", CMD_PREVIOUS_TAB, @"[", cmd | shift)];
    for (NSInteger n = 0; n < 9; n++) {
        NSString *digit = [NSString stringWithFormat:@"%ld", (long)n + 1];
        [tabs addItem:hidden(command_item([@"Tab " stringByAppendingString:digit], CMD_SWITCH_TAB_0 + n, digit, cmd))];
    }
    [bar insertItem:submenu_item(tabs) atIndex:[bar indexOfItem:window_top]];

    // File has both closing commands. ui keeps its own reference to its Close item, so it stays
    // valid; AppKit pairs that item with a Close All.
    for (NSMenuItem *i in window_top.submenu.itemArray.copy) {
        if (i.action == @selector(performClose:) || i.action == NSSelectorFromString(@"closeAll:")) {
            [window_top.submenu removeItem:i];
        }
    }

    for (NSWindow *w in NSApp.windows) attach(w);
    return 1;
}

// ---- Queues --------------------------------------------------------------------------------

void draft_set_quit_ready(uint32_t ready) { g_quit_ready = ready != 0; }

uint32_t draft_next_command(void) {
    if (g_commands.count == 0) return 0;
    uint32_t c = g_commands[0].unsignedIntValue;
    [g_commands removeObjectAtIndex:0];
    return c;
}

// Byte length of the oldest path, or 0 when none waits (empty paths are never queued).
uint64_t draft_open_path_len(void) { return g_paths.firstObject.length; }

uint64_t draft_take_open_path(uint8_t *out, size_t cap) {
    NSData *d = g_paths.firstObject;
    if (!d) return 0;
    [g_paths removeObjectAtIndex:0];
    if (cap < d.length) return 0;
    memcpy(out, d.bytes, d.length);
    return d.length;
}

uint32_t draft_next_right_click(double *x, double *y) {
    NSValue *v = g_right_clicks.firstObject;
    if (!v) return 0;
    [g_right_clicks removeObjectAtIndex:0];
    *x = v.pointValue.x;
    *y = v.pointValue.y;
    return 1;
}

// ---- Window --------------------------------------------------------------------------------

void draft_set_document_edited(uint32_t edited) {
    NSWindow *w = ui_window();
    if (w && w.documentEdited != (edited != 0)) w.documentEdited = edited != 0;
}

void draft_set_traffic_lights(double x, double y) {
    if (!isfinite(x) || !isfinite(y)) return;
    g_lights_set = true;
    g_lights_x = x;
    g_lights_y = y;
    for (NSWindow *w in NSApp.windows) attach(w);
}

void draft_titlebar_double_click(void) {
    NSWindow *w = ui_window();
    if (!w || (w.styleMask & NSWindowStyleMaskFullScreen)) return;
    NSUserDefaults *d = NSUserDefaults.standardUserDefaults;
    NSString *action = [d stringForKey:@"AppleActionOnDoubleClick"];
    if ([action isEqualToString:@"None"]) return;
    if ([action isEqualToString:@"Minimize"]) { [w miniaturize:nil]; return; }
    // "Fill" has no public API; zooming is the nearest behaviour.
    [w zoom:nil];
}

uint32_t draft_begin_window_drag(void) {
    NSEvent *down = g_last_down;
    NSWindow *w = down.window;
    if (!w || (w.styleMask & NSWindowStyleMaskFullScreen)) return 0;
    g_last_down = nil;
    [w performWindowDragWithEvent:down];
    // The window server may keep the release, which would leave ui's pointer capture held.
    NSEvent *up = [NSEvent mouseEventWithType:NSEventTypeLeftMouseUp location:down.locationInWindow
                                modifierFlags:0 timestamp:NSProcessInfo.processInfo.systemUptime
                                 windowNumber:w.windowNumber context:nil eventNumber:down.eventNumber
                                   clickCount:down.clickCount pressure:0];
    if (up) [NSApp postEvent:up atStart:NO];
    return 1;
}

// ---- Alerts --------------------------------------------------------------------------------

static NSModalResponse run_alert(NSAlert *a) {
    if (!NSThread.isMainThread || !NSApp) return NSModalResponseAbort;
    @autoreleasepool {
        NSWindow *before = ui_window();
        [NSApp activateIgnoringOtherApps:YES];
        NSModalResponse r = [a runModal];
        [a.window orderOut:nil];
        if (before && is_open(before) && !before.isMiniaturized) [before makeKeyAndOrderFront:nil];
        wake();
        return r;
    }
}

// 1 save, 2 discard, anything else cancel.
uint32_t draft_confirm_close(const uint8_t *name, size_t name_len) {
    NSAlert *a = [NSAlert new];
    a.alertStyle = NSAlertStyleWarning;
    a.messageText = @"Unsaved Changes";
    a.informativeText = [NSString stringWithFormat:@"Save changes to %@ before closing this tab?", to_string(name, name_len)];
    [a addButtonWithTitle:@"Save"];
    NSButton *discard = [a addButtonWithTitle:@"Discard"];
    discard.hasDestructiveAction = YES;
    discard.keyEquivalent = @"d";
    discard.keyEquivalentModifierMask = NSEventModifierFlagCommand;
    [a addButtonWithTitle:@"Cancel"].keyEquivalent = @"\e";
    switch (run_alert(a)) {
        case NSAlertFirstButtonReturn: return 1;
        case NSAlertSecondButtonReturn: return 2;
        default: return 0;
    }
}

void draft_alert(uint32_t level, const uint8_t *title, size_t title_len, const uint8_t *body, size_t body_len) {
    NSAlert *a = [NSAlert new];
    a.alertStyle = level == 2 ? NSAlertStyleCritical : level == 1 ? NSAlertStyleWarning : NSAlertStyleInformational;
    a.messageText = to_string(title, title_len);
    a.informativeText = to_string(body, body_len);
    [a addButtonWithTitle:@"OK"];
    (void)run_alert(a);
}

uint32_t draft_confirm(const uint8_t *title, size_t title_len, const uint8_t *body, size_t body_len) {
    NSAlert *a = [NSAlert new];
    a.messageText = to_string(title, title_len);
    a.informativeText = to_string(body, body_len);
    [a addButtonWithTitle:@"Yes"];
    [a addButtonWithTitle:@"No"].keyEquivalent = @"\e";
    return run_alert(a) == NSAlertFirstButtonReturn;
}

// ---- Fetch ---------------------------------------------------------------------------------

enum { FETCH_IDLE, FETCH_RUNNING, FETCH_DONE, FETCH_FAILED };
static const NSUInteger FETCH_CAP = 4u << 20;
static const NSTimeInterval FETCH_TIMEOUT = 15;

static os_unfair_lock g_fetch_lock = OS_UNFAIR_LOCK_INIT;
static int g_fetch_state;
static uint32_t g_fetch_status;
static NSData *g_fetch_data;      // the body, or a UTF-8 message when FETCH_FAILED

static bool is_https(NSURL *u) {
    return u.host.length > 0 && [u.scheme caseInsensitiveCompare:@"https"] == NSOrderedSame;
}

@interface DraftFetch : NSObject <NSURLSessionDataDelegate>
@end

@implementation DraftFetch {
    NSMutableData *_body;
    NSString *_problem;
}
- (void)URLSession:(NSURLSession *)s task:(NSURLSessionTask *)t willPerformHTTPRedirection:(NSHTTPURLResponse *)r
        newRequest:(NSURLRequest *)request completionHandler:(void (^)(NSURLRequest *))done {
    (void)s; (void)r;
    if (is_https(request.URL)) { done(request); return; }
    _problem = @"The server redirected to an insecure address";
    done(nil);
    [t cancel];
}
- (void)URLSession:(NSURLSession *)s dataTask:(NSURLSessionDataTask *)t didReceiveData:(NSData *)data {
    (void)s;
    if (_problem) return;
    if (!_body) _body = [NSMutableData data];
    if (_body.length + data.length > FETCH_CAP) {
        _problem = @"The response was larger than 4 MB";
        _body = nil;
        [t cancel];
        return;
    }
    [_body appendData:data];
}
- (void)URLSession:(NSURLSession *)s task:(NSURLSessionTask *)t didCompleteWithError:(NSError *)error {
    NSHTTPURLResponse *r = (NSHTTPURLResponse *)t.response;
    if (!_problem && error) _problem = error.localizedDescription ?: @"The request failed";
    if (!_problem && ![r isKindOfClass:NSHTTPURLResponse.class]) _problem = @"The server sent no HTTP response";
    os_unfair_lock_lock(&g_fetch_lock);
    g_fetch_status = _problem ? 0 : (uint32_t)r.statusCode;
    g_fetch_data = _problem ? [_problem dataUsingEncoding:NSUTF8StringEncoding] : (_body ?: [NSData data]);
    g_fetch_state = _problem ? FETCH_FAILED : FETCH_DONE;
    os_unfair_lock_unlock(&g_fetch_lock);
    [s finishTasksAndInvalidate];
    dispatch_async(dispatch_get_main_queue(), ^{ wake(); });
}
@end

uint32_t draft_fetch_start(const uint8_t *url, size_t url_len, const uint8_t *agent, size_t agent_len) {
    @autoreleasepool {
        NSURL *u = [NSURL URLWithString:to_string(url, url_len)];
        NSString *ua = to_string(agent, agent_len);
        if (!is_https(u) || [ua rangeOfCharacterFromSet:NSCharacterSet.controlCharacterSet].location != NSNotFound) return 0;
        os_unfair_lock_lock(&g_fetch_lock);
        bool idle = g_fetch_state == FETCH_IDLE;
        if (idle) g_fetch_state = FETCH_RUNNING;
        os_unfair_lock_unlock(&g_fetch_lock);
        if (!idle) return 0;
        NSURLSessionConfiguration *c = NSURLSessionConfiguration.ephemeralSessionConfiguration;
        c.timeoutIntervalForRequest = FETCH_TIMEOUT;
        c.timeoutIntervalForResource = FETCH_TIMEOUT;
        c.HTTPCookieStorage = nil;
        c.URLCache = nil;
        c.URLCredentialStorage = nil;
        NSMutableURLRequest *req = [NSMutableURLRequest requestWithURL:u];
        if (ua.length) [req setValue:ua forHTTPHeaderField:@"User-Agent"];
        NSURLSession *session = [NSURLSession sessionWithConfiguration:c delegate:[DraftFetch new] delegateQueue:nil];
        [[session dataTaskWithRequest:req] resume];
        return 1;
    }
}

// 0 nothing yet, 1 response, 2 error. `len` sizes the buffer for draft_fetch_take.
uint32_t draft_fetch_poll(uint32_t *status, uint64_t *len) {
    os_unfair_lock_lock(&g_fetch_lock);
    int state = g_fetch_state;
    *status = g_fetch_status;
    *len = state >= FETCH_DONE ? g_fetch_data.length : 0;
    os_unfair_lock_unlock(&g_fetch_lock);
    return state == FETCH_DONE ? 1 : state == FETCH_FAILED ? 2 : 0;
}

// Copies the finished body or message and makes room for the next fetch.
uint64_t draft_fetch_take(uint8_t *out, size_t cap) {
    os_unfair_lock_lock(&g_fetch_lock);
    NSData *d = g_fetch_state >= FETCH_DONE ? g_fetch_data : nil;
    if (d) { g_fetch_data = nil; g_fetch_state = FETCH_IDLE; }
    os_unfair_lock_unlock(&g_fetch_lock);
    if (!d || cap < d.length) return 0;
    if (d.length) memcpy(out, d.bytes, d.length);
    return d.length;
}
