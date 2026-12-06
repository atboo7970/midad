# 15_static_root_filesystem

`static:` is a filesystem read capability that the permission model does not see: it needs no `fs_read` entry, `midad check` reports ok, and `static: "/"` serves /etc/passwd to any client that can reach the listener. The only gate is `listen`.
