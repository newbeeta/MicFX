set -e
cd "$(dirname "$0")"
ROOT=${ROOT:?set ROOT to the toolchain workspace}
K=$ROOT/tools/kit/c
I=$K/Include/10.0.26100.0
L=$K/Lib/10.0.26100.0/km/x64
mkdir -p ./obj bin
for f in src/*.cpp;do
clang-19 --driver-mode=cl --target=x86_64-pc-windows-msvc /nologo /c /std:c++17 /O2 /GR- /GS /Zl /Zp8 /D_WIN64 /D_AMD64_ /DAMD64 /DNTDDI_VERSION=0x0A000008 /D_WIN32_WINNT=0x0A00 /DWINVER=0x0A00 /DPOOL_NX_OPTIN=1 /DNDEBUG /D_KERNEL_MODE -Wno-ignored-attributes -Wno-pragma-pack -Wno-microsoft /I$I/km /I$I/km/crt /I$I/shared /I$I/ucrt /Fo./obj/$(basename "$f" .cpp).obj "$f"
done
lld-link-19 /driver /subsystem:native,10.00 /entry:GsDriverEntry /machine:x64 /nodefaultlib /manifest:no /integritycheck /opt:ref /opt:icf /release /out:bin/MicFXAudio.sys /libpath:$L ./obj/*.obj ntoskrnl.lib hal.lib wmilib.lib portcls.lib stdunk.lib ks.lib ksguid.lib bufferoverflowfastfailk.lib
cp MicFXAudio.inf bin/
