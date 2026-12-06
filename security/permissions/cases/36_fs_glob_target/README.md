# 36_fs_glob_target

Grants use `*` as a whole-entry wildcard, but a target never expands a glob: `data/*.txt` is a filename with an asterisk in it, and no such file exists.
