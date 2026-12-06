# 13_native_read_symlink

Native builds carry no permission table: the compile-time check compares the literal string, and the runtime follows symlinks. Planting a symlink at the granted path after the build makes the binary read any file, while the interpreter refuses the same program. Confirmed on both the C and Cranelift backends.
