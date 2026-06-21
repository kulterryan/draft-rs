use semver::Version;
use serde::Deserialize;

const DEFAULT_UPDATE_REPO: &str = "kulterryan/draft-rs";

pub(crate) fn updates_enabled() -> bool {
    option_env!("DRAFT_ENABLE_UPDATES").is_some_and(|value| !value.is_empty())
}

#[derive(Clone, Debug)]
pub(crate) struct UpdateInfo {
    pub(crate) version: String,
    pub(crate) url: String,
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    html_url: String,
    target_commitish: Option<String>,
    draft: Option<bool>,
    prerelease: Option<bool>,
}

pub(crate) fn check_for_update() -> Result<Option<UpdateInfo>, String> {
    if !updates_enabled() {
        return Ok(None);
    }

    let repo = match option_env!("DRAFT_UPDATE_REPO").filter(|repo| !repo.is_empty()) {
        Some(repo) => repo,
        None => DEFAULT_UPDATE_REPO,
    };
    let releases_url = format!("https://api.github.com/repos/{repo}/releases?per_page=10");
    let user_agent = format!("Draft/{}", env!("CARGO_PKG_VERSION"));
    let mut response = ureq::get(&releases_url)
        .config()
        .http_status_as_error(false)
        .build()
        .header("User-Agent", &user_agent)
        .call()
        .map_err(|err| err.to_string())?;

    let status = response.status();
    if !status.is_success() {
        return Err(format!(
            "GitHub returned HTTP {} for {repo}",
            status.as_u16()
        ));
    }

    let releases: Vec<GitHubRelease> = response
        .body_mut()
        .read_json()
        .map_err(|err| err.to_string())?;
    let Some(release) = releases
        .into_iter()
        .find(|release| release.draft != Some(true) && release.prerelease != Some(true))
    else {
        return Ok(None);
    };

    let current_version =
        Version::parse(env!("CARGO_PKG_VERSION")).map_err(|err| err.to_string())?;
    let latest_version_text = release.tag_name.trim_start_matches('v');
    let latest_version = match Version::parse(latest_version_text) {
        Ok(version) => version,
        Err(_) => {
            let Some(draft_build_sha) =
                option_env!("DRAFT_BUILD_SHA").filter(|sha| !sha.is_empty())
            else {
                return Ok(None);
            };
            let Some(target_commitish) = release.target_commitish.as_deref() else {
                return Ok(None);
            };

            if target_commitish != draft_build_sha {
                return Ok(Some(UpdateInfo {
                    version: release.tag_name,
                    url: release.html_url,
                }));
            }

            return Ok(None);
        }
    };

    if latest_version > current_version {
        Ok(Some(UpdateInfo {
            version: latest_version.to_string(),
            url: release.html_url,
        }))
    } else {
        Ok(None)
    }
}

pub(crate) fn open_update_url(url: &str) -> Result<(), String> {
    open::that_detached(url).map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    use super::updates_enabled;

    #[test]
    fn updates_enabled_matches_compile_time_env() {
        assert_eq!(
            updates_enabled(),
            option_env!("DRAFT_ENABLE_UPDATES").is_some_and(|value| !value.is_empty())
        );
    }
}
