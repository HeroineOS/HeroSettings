# HeroSettings

`herosettings`: one window for the system's settings, built with HeroUI.

Each page (Appearance, Display, Sound, Network, Bluetooth, Keyboard, Mouse, Power, Default apps,
Printers) lists the programs on your system that handle it: HeroineOS's own, XFCE's, GNOME's
and others. The dropdown at the top picks which one the page uses; "Choose a program..." points
it at any other. The choice is remembered in `~/.config/hero/settings.toml`.

- Sound: volume and mute are set directly through `wpctl`, `pactl` or `amixer`.
- Display: brightness is set through `brightnessctl`.
- Network: shows the active connection when `nmcli` exists.
- Everything else opens the chosen program.

Nothing is required: a page whose programs aren't installed says so and offers to pick one.

HeroineOS's own look-and-feel settings (theme, bar, launcher, wallpaper, notifications) are customized only in HeroAppearance; the Appearance page here opens it. Future Hero settings tools (display, bluetooth, power...) are meant to show their pages inside this window.
