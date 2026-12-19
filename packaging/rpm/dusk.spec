Name:           dusk-terminal
Version:        %{dusk_version}
Release:        1
Summary:        Wayland drop-down terminal with tabs and split panes
License:        LicenseRef-Dusk
URL:            https://github.com/serchrod/dusk
ExclusiveArch:  x86_64

%description
GTK4 and VTE terminal with nested panes, searchable scrollback, session
restoration and a standard window fallback for non-Layer-Shell desktops.

%install
mkdir -p "%{buildroot}"
cp -a "%{stage}/." "%{buildroot}/"

%files
/usr/bin/dusk
/usr/share/applications/io.github.serchrod.Dusk.desktop
/usr/share/icons/hicolor/scalable/apps/io.github.serchrod.Dusk.svg
/usr/share/dusk
/etc/xdg/autostart/io.github.serchrod.Dusk.desktop
%doc /usr/share/doc/dusk-terminal
