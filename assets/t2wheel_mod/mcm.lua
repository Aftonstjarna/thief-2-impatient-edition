if mcm_registry and mcm_registry.register then
    mcm_registry.register({
        id = "t2ie",
        title = "Thief II: Impatient Edition",
        subtitle = "Mechanical Eye zoom binds",
        items = {
            { type = "header", label = "Keybinds (user.bnd)" },
            {
                type = "bind",
                filter = "kbm",
                label = "Zoom In (KBM)",
                command = "zoominsome",
                desc = "Zoom in with the mechanical eye."
            },
            {
                type = "bind",
                filter = "kbm",
                label = "Zoom Out (KBM)",
                command = "zoomoutsome",
                desc = "Zoom out with the mechanical eye."
            },
            {
                type = "bind",
                filter = "kbm",
                label = "Zoom Reset (KBM)",
                command = "zoomoutfull",
                desc = "Reset mechanical eye zoom back to normal view."
            },
            {
                type = "bind",
                filter = "gamepad",
                label = "Zoom In (Gamepad)",
                command = "zoominsome",
                desc = "Gamepad binding to zoom in with the mechanical eye."
            },
            {
                type = "bind",
                filter = "gamepad",
                label = "Zoom Out (Gamepad)",
                command = "zoomoutsome",
                desc = "Gamepad binding to zoom out with the mechanical eye."
            },
            {
                type = "bind",
                filter = "gamepad",
                label = "Zoom Reset (Gamepad)",
                command = "zoomoutfull",
                desc = "Gamepad binding to reset mechanical eye zoom."
            }
        }
    })
end
