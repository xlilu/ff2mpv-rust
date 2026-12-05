use std::env;
#[cfg(target_os = "macos")]
use std::ffi::{OsStr, OsString};
use std::io;
#[cfg(target_os = "macos")]
use std::path::PathBuf;
use std::process;

use serde_json::json;

use crate::browser;
use crate::config::Config;
use crate::error::FF2MpvError;

pub enum Command {
    ShowHelp,
    ShowManifest,
    ShowManifestChromium,
    ValidateConfig,
    FF2Mpv,
}

#[allow(clippy::unnecessary_wraps, reason = "More readable in show_help")]
impl Command {
    pub fn execute(&self) -> Result<(), FF2MpvError> {
        match self {
            Command::ShowHelp => Self::show_help(),
            Command::ShowManifest => Self::show_manifest(false),
            Command::ShowManifestChromium => Self::show_manifest(true),
            Command::ValidateConfig => Self::validate_config(),
            Command::FF2Mpv => Self::ff2mpv(),
        }
    }

    fn show_help() -> Result<(), FF2MpvError> {
        println!("Usage: ff2mpv-rust <command>");
        println!("Commands:");
        println!("  help: prints help message");
        println!("  manifest: prints manifest for Firefox configuration");
        println!("  manifest_chromium: prints manifest for Chromium/Chrome configuration");
        println!("  validate: checks configration file for validity");
        println!("Note: Invalid commands won't fail");
        println!("Note: It will assume that binary is called from browser, blocking for input");

        Ok(())
    }

    fn show_manifest(chromium: bool) -> Result<(), FF2MpvError> {
        let executable_path = env::current_exe()?;
        let allowed_keyvalue = if chromium {
            (
                "allowed_origins",
                "chrome-extension://ephjcajbkgplkjmelpglennepbpmdpjg/",
            )
        } else {
            ("allowed_extensions", "ff2mpv@yossarian.net")
        };

        let manifest = json!({
            "name": "ff2mpv",
            "description": "ff2mpv's external manifest",
            "path": executable_path,
            "type": "stdio",
            allowed_keyvalue.0: [allowed_keyvalue.1]
        });

        let manifest = serde_json::to_string_pretty(&manifest)?;
        println!("{manifest}");

        Ok(())
    }

    fn validate_config() -> Result<(), FF2MpvError> {
        Config::parse_config_file()?;
        println!("Config is valid!");

        Ok(())
    }

    fn ff2mpv() -> Result<(), FF2MpvError> {
        let config = Config::build();
        let ff2mpv_message = browser::get_mpv_message()?;
        let args = [config.player_args, ff2mpv_message.options].concat();
        Command::launch_mpv(config.player_command, args, &ff2mpv_message.url)?;
        browser::send_reply()?;

        Ok(())
    }

    fn launch_mpv(command: String, args: Vec<String>, url: &str) -> Result<(), io::Error> {
        let mut command = process::Command::new(command);

        command.stdin(process::Stdio::null());
        command.stdout(process::Stdio::null());
        command.stderr(process::Stdio::null());
        command.args(args);
        command.arg(url);

        Command::detach_mpv(&mut command);
        #[cfg(target_os = "macos")]
        Command::extend_path(&mut command);

        command.spawn()?;

        Ok(())
    }

    // NOTE: Make sure the subprocess is not killed.
    //       See https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/Native_messaging#closing_the_native_app

    #[cfg(unix)]
    fn detach_mpv(command: &mut process::Command) {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }

    #[cfg(windows)]
    fn detach_mpv(command: &mut process::Command) {
        use std::os::windows::process::CommandExt;
        use windows::Win32::System::Threading::CREATE_BREAKAWAY_FROM_JOB;
        command.creation_flags(CREATE_BREAKAWAY_FROM_JOB.0);
    }

    // NOTE: GUI browsers on macOS inherit a minimal PATH from launchd
    //       without Homebrew, MacPorts, or mpv.app directories.
    #[cfg(target_os = "macos")]
    fn extend_path(command: &mut process::Command) {
        if let Some(path) = Self::build_macos_path(env::var_os("PATH").as_deref()) {
            command.env("PATH", path);
        }
    }

    #[cfg(target_os = "macos")]
    fn build_macos_path(current: Option<&OsStr>) -> Option<OsString> {
        const EXTRA_PATHS: [&str; 4] = [
            "/opt/homebrew/bin",
            "/usr/local/bin",
            "/opt/local/bin",
            "/Applications/mpv.app/Contents/MacOS",
        ];

        let mut paths = Vec::new();
        if let Some(current) = current {
            paths.extend(env::split_paths(current).filter(|dir| !dir.as_os_str().is_empty()));
        }
        for dir in EXTRA_PATHS.map(PathBuf::from) {
            if !paths.contains(&dir) {
                paths.push(dir);
            }
        }

        env::join_paths(paths).ok()
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn macos_path_appends_missing_dirs_without_duplicates() {
        let joined =
            Command::build_macos_path(Some(OsStr::new("/usr/bin:/opt/homebrew/bin:"))).unwrap();
        let paths: Vec<PathBuf> = env::split_paths(&joined).collect();

        assert_eq!(
            paths,
            vec![
                PathBuf::from("/usr/bin"),
                PathBuf::from("/opt/homebrew/bin"),
                PathBuf::from("/usr/local/bin"),
                PathBuf::from("/opt/local/bin"),
                PathBuf::from("/Applications/mpv.app/Contents/MacOS"),
            ]
        );
    }

    #[test]
    fn macos_path_handles_missing_env() {
        let joined = Command::build_macos_path(None).unwrap();
        let paths: Vec<PathBuf> = env::split_paths(&joined).collect();

        assert_eq!(
            paths,
            vec![
                PathBuf::from("/opt/homebrew/bin"),
                PathBuf::from("/usr/local/bin"),
                PathBuf::from("/opt/local/bin"),
                PathBuf::from("/Applications/mpv.app/Contents/MacOS"),
            ]
        );
    }
}
