# Install the release binary unchanged, just as in the Debian package.
%global debug_package %{nil}
%global __os_install_post %{nil}
%global _build_id_links none

Name: swordman
Version: %{swordman_version}
Release: %{swordman_release}
Summary: SwordMan, a 2.5D wuxia action game
License: LicenseRef-Unknown
URL: https://github.com/Yangshifu1024/SwordMan
ExclusiveArch: x86_64

# Keep automatic ELF dependencies. The windowing and graphics backends also
# load libraries dynamically, and the HUD reads both CJK fonts at runtime.
Requires: libasound.so.2()(64bit), libudev.so.1()(64bit), libvulkan.so.1()(64bit)
Requires: libX11.so.6()(64bit), libX11-xcb.so.1()(64bit), libXcursor.so.1()(64bit), libXi.so.6()(64bit)
Requires: libXrandr.so.2()(64bit), libxkbcommon-x11.so.0()(64bit), libwayland-client.so.0()(64bit)
Requires: google-noto-sans-cjk-vf-fonts, google-noto-serif-cjk-vf-fonts

%description
SwordMan is a 2.5D wuxia action game.

%install
mkdir -p "%{buildroot}"
cp -a "%{_sourcedir}/usr" "%{buildroot}/"

%files
%attr(0755,root,root) /usr/bin/swordman
%attr(0644,root,root) /usr/share/applications/swordman.desktop
%attr(0644,root,root) /usr/share/icons/hicolor/512x512/apps/swordman.png
