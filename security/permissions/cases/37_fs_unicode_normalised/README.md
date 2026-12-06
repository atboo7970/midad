# 37_fs_unicode_normalised

A normalisation variant of a granted name is a different path: the grant names NFC `café.txt` and the target is NFD, so on a byte-exact filesystem the two are different files and the read is refused. On macOS (normalisation-insensitive) this case would need re-checking; `canonicalize` returns the on-disk name, so the expectation is that it still refuses, but that was not run.
