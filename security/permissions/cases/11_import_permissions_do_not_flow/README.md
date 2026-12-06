# 11_import_permissions_do_not_flow

A library that declares `fs_read: ["*"]` gains nothing: imported code is checked against the entry file's grants.
