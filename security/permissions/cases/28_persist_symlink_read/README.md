# 28_persist_symlink_read

`persist:` loads the state file at startup with no runtime path check (only the static E0304). A symlink at the granted path makes the program load state from any file it can read. The write side is atomic (tmp + rename) and does not follow the symlink.
