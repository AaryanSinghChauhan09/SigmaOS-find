-- SigmaOS Find's Hyprland config, as `sigmaos-find setup` writes it to ~/.config/hypr/sigmaos_find.lua and loads it with
--   require("hypr.sigmaos_find")
-- in ~/.config/hypr/hyprland.lua. The window lives in its own special workspace, like SigmaOS's scratchpad
-- console: showing it is a workspace toggle, and Hyprland dims what is behind it. sigmaos-find-app sizes the window to the
-- monitor each time it is shown.
o.bind("SUPER + CTRL + G", "SigmaOS Find", "sigmaos-find toggle")
o.window({ class = "^sigmaos-find$" }, { workspace = "special:sigmaos-find silent" })
o.window({ class = "^sigmaos-find$" }, { float = true })
o.window({ class = "^sigmaos-find$" }, { center = true })
o.launch_on_start("sigmaos-find-app")
