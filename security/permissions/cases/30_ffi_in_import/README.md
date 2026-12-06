# 30_ffi_in_import

An imported module cannot bring its own ffi grant: the native bridge is checked against the entry file's permissions.
