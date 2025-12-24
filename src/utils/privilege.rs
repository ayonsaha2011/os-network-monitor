use anyhow::{bail, Result};

pub fn check_root_privileges() -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        // Check if running as root (UID 0)
        let uid = unsafe { libc::getuid() };

        if uid != 0 {
            bail!(
                "This program requires root privileges for packet capture.\n\
                 Please run with sudo:\n\
                 \n\
                 sudo netmon tui\n\
                 sudo netmon stream\n"
            );
        }
    }

    #[cfg(not(unix))]
    {
        bail!("This program is only supported on Unix-like systems");
    }

    Ok(())
}

pub fn is_root() -> bool {
    #[cfg(unix)]
    {
        let uid = unsafe { libc::getuid() };
        uid == 0
    }

    #[cfg(not(unix))]
    {
        false
    }
}
