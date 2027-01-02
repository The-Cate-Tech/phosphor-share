# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Dennis Walter Godowsky
#
# RPM for RHEL 10 / Rocky 10 / AlmaLinux 10. Built offline from the vendored
# tarball, which carries this spec:
#   rpmbuild -ta phosphor-share-0.1.1-vendored.tar.gz
# A package names the computer that built it; this says none.
%global _buildhost localhost
%global debug_package %{nil}
%global app_id io.github.the_cate_tech.PhosphorShare
# The window's libraries are recommended, not required (D11): on a server without a
# desktop the terminal program must still install and run.
%global __requires_exclude_from ^%{_libexecdir}/phosphor-share-window$

Name:           phosphor-share
Version:        0.1.1
Release:        1%{?dist}
Summary:        Send files between your own devices, without a cloud
# The programs also contain Rust crates under these licences; see THIRD-PARTY.md.
License:        GPL-3.0-or-later AND MIT AND (MIT OR Apache-2.0) AND (Apache-2.0 AND ISC) AND (Apache-2.0 OR ISC OR MIT) AND ISC AND BSD-3-Clause AND (Unlicense OR MIT) AND Unicode-3.0
URL:            https://github.com/The-Cate-Tech/phosphor-share
Source0:        %{url}/releases/download/v%{version}/%{name}-%{version}-vendored.tar.gz

BuildRequires:  rust >= 1.92
BuildRequires:  cargo
BuildRequires:  gcc
BuildRequires:  make
BuildRequires:  pkgconfig(gtk4) >= 4.14
BuildRequires:  pkgconfig(libadwaita-1) >= 1.5
BuildRequires:  desktop-file-utils
BuildRequires:  libappstream-glib

Requires:       hicolor-icon-theme
Recommends:     gtk4 >= 4.14
Recommends:     libadwaita >= 1.5
# GTK stops at start without it and doesn't ask for it.
Recommends:     libglvnd-gles
# "Let other devices reach this PC"
Recommends:     firewalld

%description
Sends files, folders and messages between your own devices over the local network.
No account, no cloud, no server in between. Works with other PCs that have Phosphor
Share, and with phones and PCs that have LocalSend. Other devices see a nickname,
not this computer's name. Nothing arrives without a yes, except from devices you
trust, which prove who they are with a key. Has a window and a terminal mode. No
telemetry.

%prep
%autosetup

%build
make CARGO_FLAGS="--frozen --offline"

%install
%make_install PREFIX=%{_prefix}

%check
cargo test --release --frozen --offline --workspace
%{buildroot}%{_bindir}/phosphor-share --selftest
desktop-file-validate %{buildroot}%{_datadir}/applications/%{app_id}.desktop
appstream-util validate-relax --nonet %{buildroot}%{_metainfodir}/%{app_id}.metainfo.xml

%files
%license LICENSE THIRD-PARTY.md TRADEMARKS.md
%doc README.md CHANGELOG.md DECISIONS.md PRIVACY.md SECURITY.md
%{_bindir}/phosphor-share
%{_libexecdir}/phosphor-share-window
%{_datadir}/applications/%{app_id}.desktop
%{_metainfodir}/%{app_id}.metainfo.xml
# Tells Phosphor Local AI that Share is here, and how it works. Shared by all Phosphor apps.
%dir %{_datadir}/phosphor
%dir %{_datadir}/phosphor/tools
%dir %{_datadir}/phosphor/guides
%{_datadir}/phosphor/tools/phosphor-share.json
%{_datadir}/phosphor/guides/phosphor-share.md
%{_mandir}/man1/phosphor-share.1*
%{_datadir}/icons/hicolor/*/apps/%{app_id}.*

%changelog
* Fri Jan 01 2027 Dennis Walter Godowsky - 0.1.1-1
- Check for updates gives a real answer

* Wed Dec 30 2026 Dennis Walter Godowsky - 0.1.0-1
- First release
