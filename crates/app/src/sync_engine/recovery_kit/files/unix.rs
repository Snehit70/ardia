use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;

pub fn root_of_this_user(shared: PathBuf) -> PathBuf {
    root_of(unsafe { libc::getuid() }, shared)
}

fn root_of(user: u32, shared: PathBuf) -> PathBuf {
    let taken = std::fs::symlink_metadata(&shared).is_ok_and(|meta| meta.uid() != user);
    if !taken {
        return shared;
    }
    let mut own = shared.into_os_string();
    own.push(format!(" {user}"));
    own.into()
}

pub fn still_running(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    let Ok(pid) = libc::pid_t::try_from(pid) else {
        return false;
    };
    let answered = unsafe { libc::kill(pid, 0) };
    answered == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kit_folder_another_user_made_first_leaves_this_user_their_own() {
        let shared = tempfile::tempdir().unwrap();
        let root = shared.path().join("Ardia Recovery Kit");
        let me = unsafe { libc::getuid() };
        assert_eq!(root_of(me, root.clone()), root);
        std::fs::create_dir(&root).unwrap();
        assert_eq!(root_of(me, root.clone()), root);
        let other = me + 1;
        let own = shared.path().join(format!("Ardia Recovery Kit {other}"));
        assert_eq!(root_of(other, root), own);
    }
}
