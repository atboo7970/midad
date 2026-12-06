# 27_cwd_relative_grant

Relative grants are resolved against the process working directory, not the directory of the .md file. `midad run /p/proj/main.md` started from /q makes `fs_read: ["data/**"]` mean /q/data/**: the same program reads a different file, and a reviewer reading the grant cannot tell which directory it covers.
