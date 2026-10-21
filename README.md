# HeroSettings

`herosettings`: one window for the system's settings, built with HeroUI.

Each system page (Display, Sound, Network, Bluetooth, Keyboard, Mouse, Power, Default apps,
Printers) lists the programs on your system that handle it: HeroineOS's own, XFCE's, GNOME's
and others. The dropdown at the top picks which one the page uses; "Choose a program..." points
it at any other. The choice is remembered in `~/.config/hero/settings.toml`.

- Sound: volume and mute are set directly through `wpctl`, `pactl` or `amixer`.
- Display: brightness is set through `brightnessctl`.
- Network: shows the active connection when `nmcli` exists.
- Everything else opens the chosen program.

Nothing is required: a page whose programs aren't installed says so and offers to pick one.

The HeroineOS pages (Theme, Bar, Launcher, Wallpaper, Notifications) are built in: they are
HeroAppearance's pages, shown here, so their settings are right in this window.
