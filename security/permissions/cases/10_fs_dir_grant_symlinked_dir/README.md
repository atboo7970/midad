# 10_fs_dir_grant_symlinked_dir

A directory grant is resolved at check time. If the granted directory is (or becomes) a symlink, the grant covers wherever it points: `data2/**` with `data2 -> /etc` reads /etc/passwd. The interpreter defends the last path component but not the granted directory itself.
