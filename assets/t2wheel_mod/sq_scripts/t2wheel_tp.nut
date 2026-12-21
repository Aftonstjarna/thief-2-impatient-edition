// Global Weapon Wheel+ (tfwheel.kpf) synchronization for Thief II and The Black Parade.
// Only registers entries whose archetypes actually exist in the currently loaded gamesys,
// leaving vanilla Thief I wheels untouched.

class T2WheelTpSync extends SqRootScript
{
    function SyncTPWheel()
    {
        if (!("TPWheelRegistry" in getroottable()))
            ::TPWheelRegistry <- {};

        local stale = [
            "t2_vinearrow", "t2_flare", "t2_flashmine", "t2_invispotion",
            "t2_slowfall", "t2_scoutorb", "t2_frogegg", "t2_explosivecharge",
            "t2_healingfruit",
            "tbp_smokebomb", "tbp_disruption", "tbp_tracking", "tbp_strength"
        ];
        foreach (k in stale)
        {
            if (k in ::TPWheelRegistry)
                delete ::TPWheelRegistry[k];
        }

        local hasT2 = (Object.Named("VineArrow") != 0) || (Object.Named("Flare") != 0);
        if (hasT2)
        {
            if (Object.Named("VineArrow") != 0)
            {
                ::TPWheelRegistry["t2_vinearrow"] <- {
                    key = "tp_vinearrow",
                    arch = "VineArrow",
                    angle = 180,
                    label = "Vine Arrow",
                    desc = "Produced by Viktoria's magic. This arrow can take root on grillwork as well as any surface a normal rope arrow could stick in."
                };
            }
            if (Object.Named("Flare") != 0)
            {
                ::TPWheelRegistry["t2_flare"] <- {
                    wheel = "tools",
                    after = ["flashbomb"],
                    key = "tp_flare",
                    arch = ["LitFlare", "Flare"],
                    label = "Flare",
                    desc = "Each flare will illuminate your surroundings for a short period of time."
                };
            }
            if (Object.Named("FlashMine") != 0)
            {
                ::TPWheelRegistry["t2_flashmine"] <- {
                    wheel = "tools",
                    after = ["mine", "gasmine"],
                    key = "tp_flashmine",
                    arch = "FlashMine",
                    label = "Flash Mine",
                    desc = "This grenade has a proximity sensor, and will produce a blinding flash when approached.",
                    works = [2, 2, 2]
                };
            }
            if (Object.Named("InvisiPotion") != 0)
            {
                ::TPWheelRegistry["t2_invispotion"] <- {
                    wheel = "tools",
                    after = ["speedpotion"],
                    key = "tp_invispotion",
                    arch = "InvisiPotion",
                    label = "Invisibility Potion",
                    desc = "This potion makes you invisible! Beware that it only lasts a few seconds, and does not make you inaudible."
                };
            }
            if (Object.Named("SlowFallPotion") != 0)
            {
                ::TPWheelRegistry["t2_slowfall"] <- {
                    wheel = "tools",
                    after = ["tp_invispotion", "speedpotion"],
                    key = "tp_slowfall",
                    arch = "SlowFallPotion",
                    label = "Slow-fall Potion",
                    desc = "This potion arrests some of your downward velocity when taken, and reduces the effect of gravity."
                };
            }
            if (Object.Named("CameraGrenade") != 0)
            {
                ::TPWheelRegistry["t2_scoutorb"] <- {
                    wheel = "tools",
                    after = ["compass"],
                    key = "tp_scoutorb",
                    arch = "CameraGrenade",
                    label = "Scouting Orb",
                    desc = "Connects to Garrett's mechanical eye using aetheric vibrations when dropped or thrown, allowing him to see from its location. USE key leaves this view."
                };
            }
            if (Object.Named("FrogEgg") != 0)
            {
                ::TPWheelRegistry["t2_frogegg"] <- {
                    wheel = "tools",
                    after = ["tp_flashmine", "mine"],
                    key = "t2_frogegg",
                    arch = "FrogEgg",
                    label = "Frogbeast Egg",
                    desc = "Smuggled into the city at great expense by Viktoria's agents, these items will burst soggily when thrown and produce a frog-beast, who will ally with you.",
                    works = [2, 2, 1]
                };
            }
            if (Object.Named("ExplosiveCharge") != 0)
            {
                ::TPWheelRegistry["t2_explosivecharge"] <- {
                    wheel = "tools",
                    after = ["t2_frogegg", "mine"],
                    key = "t2_explosivecharge",
                    arch = "ExplosiveCharge",
                    label = "Explosive Charge",
                    desc = "A Mechanist explosive charge."
                };
            }
            if (Object.Named("HealingFruit") != 0)
            {
                ::TPWheelRegistry["t2_healingfruit"] <- {
                    wheel = "tools",
                    after = ["healingpotion"],
                    key = "t2_healingfruit",
                    arch = "HealingFruit",
                    label = "Healing Fruit",
                    desc = "Restores a small amount of health when eaten."
                };
            }
        }

        if (Object.Named("SmokeBomb") != 0)
        {
            ::TPWheelRegistry["tbp_smokebomb"] <- {
                wheel = "tools",
                after = ["flashbomb"],
                key = "tp_smokebomb",
                arch = "SmokeBomb",
                label = "Smoke Bomb",
                desc = "This cheap bomb releases a thin, intoxicating smoke on impact that dulls the senses for a short duration. It is also said to be a rather efficient vermin repellent.",
                works = [2, 2, 1]
            };
        }
        if (Object.Named("DisruptingBomb") != 0)
        {
            ::TPWheelRegistry["tbp_disruption"] <- {
                wheel = "tools",
                after = ["tp_smokebomb", "flashbomb"],
                key = "tbp_disruption",
                arch = "DisruptingBomb",
                label = "Disruption Bomb",
                desc = "This bomb causes damage to any electric device it collides with in a small radius, resulting in a temporary blackout with electric lights or other effects with various contraptions."
            };
        }
        if (Object.Named("TrackingPotion") != 0)
        {
            ::TPWheelRegistry["tbp_tracking"] <- {
                wheel = "tools",
                after = ["speedpotion"],
                key = "tbp_tracking",
                arch = "TrackingPotion",
                label = "Spirit Potion",
                desc = "This strange potion blurs the drinker's connection to the material world. It renders whoever drinks it invisible in bright light for a time, as long as they don't move too fast."
            };
        }
        if (Object.Named("StrengthPotion") != 0)
        {
            ::TPWheelRegistry["tbp_strength"] <- {
                wheel = "tools",
                after = ["tbp_tracking", "speedpotion"],
                key = "tbp_strength",
                arch = "StrengthPotion",
                label = "Strength Potion",
                desc = "This potion provides you with enhanced strength, enough to carry heavy objects with no hindrance for example. It also makes you easier to spot, so watch out!"
            };
        }
    }

    function OnBeginScript() { SyncTPWheel(); }
    function OnDatabasePostLoad() { SyncTPWheel(); }
    function OnSim() { if (message().starting) SyncTPWheel(); }
}

if ("g_T2EyeZoomOverlay" in getroottable() && g_T2EyeZoomOverlay != null)
{
    try
    {
        DarkOverlay.RemoveHandler(g_T2EyeZoomOverlay);
    }
    catch (e)
    {
    }
    g_T2EyeZoomOverlay = null;
}

class T2EyeZoomOverlay extends IDarkOverlayHandler
{
    m_sawKeyDown = false;

    function GetConfigInt(name, defaultVal)
    {
        try
        {
            if (Engine.ConfigIsDefined(name))
            {
                local v = int_ref();
                Engine.ConfigGetInt(name, v);
                return v.tointeger();
            }
        }
        catch (e)
        {
        }
        return defaultVal;
    }

    function IsHudHidden()
    {
        try
        {
            if (!Quest.Exists("HideInterface"))
                return false;
            return Quest.Get("HideInterface").tointeger() != 0;
        }
        catch (e)
        {
            return false;
        }
    }

    function IsCommandBound(cmd)
    {
        try
        {
            return DarkUI.IsCommandBound(cmd);
        }
        catch (e)
        {
            return false;
        }
    }

    function AreDefaultsEnabled()
    {
        return GetConfigInt("t2ie_zoom_default_keys", 1) != 0;
    }

    function DrawHUD()
    {
        try
        {
            local player = Object.Named("Player");
            if (!player || !Object.Exists(player))
                return;

            // Enable keyboard capture inside DrawHUD rather than at script load time
            // so loading a save from the pause menu does not attach input to a suspended mode.
            if (AreDefaultsEnabled() && (!IsCommandBound("zoominsome") || !IsCommandBound("zoomoutsome")))
                DarkOverlay.SetKeyboardInputCapture(true);
        }
        catch (e)
        {
        }
    }

    function HandleKey(ch, keycode)
    {
        try
        {
            local player = Object.Named("Player");
            if (!player || !Object.Exists(player) || Engine.SimTime() <= 0)
                return false;
            if (IsHudHidden() || !AreDefaultsEnabled())
                return false;

            local isDown = (keycode & KB_FLAG_DOWN) != 0;
            if (isDown)
                m_sawKeyDown = true;

            if ((ch == '=' || ch == '+') && !IsCommandBound("zoominsome"))
            {
                if (isDown || !m_sawKeyDown)
                    Debug.Command("zoominsome");
                return true;
            }
            if ((ch == '-' || ch == '_') && !IsCommandBound("zoomoutsome"))
            {
                if (isDown || !m_sawKeyDown)
                    Debug.Command("zoomoutsome");
                return true;
            }
        }
        catch (e)
        {
        }
        return false;
    }
}

g_T2EyeZoomOverlay <- T2EyeZoomOverlay();
DarkOverlay.AddHandler(g_T2EyeZoomOverlay);
