export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
export SDKROOT=$DEVELOPER_DIR/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk
T=$DEVELOPER_DIR/Toolchains/XcodeDefault.xctoolchain/usr/bin
export PATH=$T:$PATH CC=$T/clang CXX=$T/clang++ AR=$T/ar
export CARGO_HOME=$TMPDIR/cargo-home CARGO_TARGET_DIR=$TMPDIR/target-handy CMAKE_POLICY_VERSION_MINIMUM=3.5 CMAKE_BUILD_PARALLEL_LEVEL=4 CMAKE_GENERATOR=Ninja
export MACOSX_DEPLOYMENT_TARGET=11.0
export SWIFTC=$T/swiftc
export CLANG_MODULE_CACHE_PATH=$TMPDIR/modcache SWIFT_MODULE_CACHE_PATH=$TMPDIR/modcache
export BUBBLEGUM_SWIFTC_FLAGS=-disable-sandbox
