# 27_cwd_relative_grant

A relative grant and a relative path both mean the directory of the `.md` file, not the directory the process was started in. Started from a directory that has its own `data/ok.txt`, the program still reads its own `data/ok.txt`.

This was a gap before 0.2.2: both sides resolved against the process working directory, so `fs_read: ["data/**"]` covered whatever `data/` the launcher happened to sit in, and a service manager or a `--watch` run from a parent directory silently changed what the program could read. Absolute paths are used exactly as written, which is how a program names one directory for certain.
