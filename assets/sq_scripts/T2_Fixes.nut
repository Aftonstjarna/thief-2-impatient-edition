// Phase 1: T2Fix & script-t2 DML companion scripts for Thief II on Thief1Remastered.exe
// Implements: PropertyScript, TrapMetaProp, T2FPlayerTally/PlayerTally, T2FLoadup/Loadup.

print("[T2Fixes] loaded\n");

// Shared DesignNote parser: parses semicolon-separated Key=Value pairs, stripping optional quotes.
function T2ParseDesignNote(dn)
{
    local out = {};
    if (dn == null || dn == "")
        return out;
    local parts = split(dn, ";");
    foreach (raw in parts)
    {
        local eq = raw.find("=");
        if (eq == null)
            continue;
        local k = strip(raw.slice(0, eq)).tolower();
        local v = strip(raw.slice(eq + 1));
        if (v.len() >= 2 && ((v[0] == '"' && v[v.len() - 1] == '"') || (v[0] == '\'' && v[v.len() - 1] == '\'')))
            v = v.slice(1, v.len() - 1);
        out[k] <- v;
    }
    return out;
}

// Evaluates TrapFlags (1=Once, 2=Invert, 4=NoOn, 8=NoOff). Returns null to ignore, or true/false for effective state.
function T2EvalTrapState(scr, isOn, firedKey = "T2TrapFired")
{
    local oid = scr.self;
    local flags = 0;
    if (Property.Possessed(oid, "TrapFlags"))
        flags = Property.Get(oid, "TrapFlags");

    if ((flags & 4) != 0 && isOn)
        return null;
    if ((flags & 8) != 0 && !isOn)
        return null;
    if ((flags & 1) != 0 && scr.IsDataSet(firedKey))
        return null;

    if ((flags & 1) != 0)
        scr.SetData(firedKey, 1);

    if ((flags & 2) != 0)
        return !isOn;
    return isOn;
}

function T2BroadcastControl(self, msgName)
{
    Link.BroadcastOnAllLinks(self, msgName, "ControlDevice");
}

// Buffered playback keeps authored speech clips intact when one schema starts the next.
function T2BufferSpeechSchema(schema, donor)
{
    local flags = Property.Get(schema, "SchPlayParams", "Flags");
    if (typeof flags == "integer" && (flags & 32) != 0)
    {
        Property.CopyFrom(schema, "SchPlayParams", donor);
        Property.Set(schema, "SchPlayParams", "Flags", flags & ~32);
    }
    return Property.Get(schema, "SchPlayParams", "Flags");
}

function T2ParseFrobMask(str)
{
    local mask = 0;
    foreach (tok in split(str, ","))
    {
        local t = strip(tok).tolower();
        if (t == "move") mask = mask | 1;
        else if (t == "script") mask = mask | 2;
        else if (t == "delete") mask = mask | 4;
        else if (t == "ignore") mask = mask | 8;
        else if (t == "focusscript") mask = mask | 16;
        else if (t == "tool cursor" || t == "toolcursor") mask = mask | 32;
        else if (t == "use ammo" || t == "useammo") mask = mask | 64;
        else if (t == "default") mask = mask | 128;
        else if (t == "deselect") mask = mask | 256;
    }
    return mask;
}

function T2CoerceValue(str)
{
    local low = strip(str).tolower();
    if (low == "true") return true;
    if (low == "false") return false;
    try {
        if (low.find(".") != null)
            return low.tofloat();
        return low.tointeger();
    } catch (e) {
        return str;
    }
}

class PropertyScript extends SqRootScript
{
    function ApplyValue(target, propName, fieldName, rawVal)
    {
        if (!Object.Exists(target) || propName == "" || rawVal == null)
            return;

        if (propName.tolower() == "frobinfo")
        {
            local parts = split(rawVal, ",");
            if (parts.len() >= 3)
            {
                Property.Set(target, "FrobInfo", "World Action", T2ParseFrobMask(parts[0]));
                Property.Set(target, "FrobInfo", "Inv Action", T2ParseFrobMask(parts[1]));
                Property.Set(target, "FrobInfo", "Tool Action", T2ParseFrobMask(parts[2]));
            }
            else if (fieldName != "")
            {
                Property.Set(target, "FrobInfo", fieldName, T2ParseFrobMask(rawVal));
            }
            return;
        }

        local val = T2CoerceValue(rawVal);
        if (fieldName != "")
            Property.Set(target, propName, fieldName, val);
        else
            Property.SetSimple(target, propName, val);
    }

    function HandleState(isOn)
    {
        local eff = T2EvalTrapState(this, isOn);
        if (eff == null)
            return;

        local dn = Property.Possessed(self, "DesignNote") ? Property.Get(self, "DesignNote") : "";
        local kv = T2ParseDesignNote(dn);
        if (!("property" in kv))
            return;

        local propName = kv["property"];
        local fieldName = ("field" in kv) ? kv["field"] : "";
        local rawVal = null;
        if (eff)
        {
            if ("onvalue" in kv) rawVal = kv["onvalue"];
            if ("onfield" in kv) fieldName = kv["onfield"];
        }
        else
        {
            if ("offvalue" in kv) rawVal = kv["offvalue"];
            if ("offfield" in kv) fieldName = kv["offfield"];
        }
        if (rawVal == null)
            return;

        local links = Link.GetAll("ControlDevice", self);
        if (links.len() == 0)
        {
            ApplyValue(self, propName, fieldName, rawVal);
        }
        else
        {
            foreach (l in links)
                ApplyValue(LinkDest(l), propName, fieldName, rawVal);
        }
    }

    function OnTurnOn() { HandleState(true); }
    function OnTurnOff() { HandleState(false); }
}

class TrapMetaProp extends SqRootScript
{
    function HandleState(isOn)
    {
        local eff = T2EvalTrapState(this, isOn);
        if (eff == null)
            return;

        local tagMap = {};
        foreach (l in Link.GetAll("ScriptParams", self))
        {
            local d = LinkTools.LinkGetData(l, "");
            if (typeof(d) != "string")
                continue;
            d = strip(d);
            if (d.len() > 1 && d.slice(0, 1).tolower() == "s")
                tagMap[d.slice(1).tolower()] <- LinkDest(l);
        }

        foreach (l in Link.GetAll("ScriptParams", self))
        {
            local d = LinkTools.LinkGetData(l, "");
            if (typeof(d) != "string")
                continue;
            d = strip(d);
            if (d.len() < 2)
                continue;
            local op = d.slice(0, 1).tolower();
            if (op != "a" && op != "r")
                continue;

            local mp = 0;
            local spec = d.slice(1);
            if (spec.len() >= 2 && spec[0] == '@')
            {
                local key = spec.slice(1).tolower();
                if (key in tagMap)
                    mp = tagMap[key];
            }
            else
            {
                mp = Object.Named(spec);
            }

            local dst = LinkDest(l);
            if (mp == 0 || !Object.Exists(mp) || !Object.Exists(dst))
                continue;

            local doAdd = (op == "a") ? eff : !eff;
            if (doAdd)
            {
                if (!Object.HasMetaProperty(dst, mp))
                    Object.AddMetaProperty(dst, mp);
            }
            else
            {
                if (Object.HasMetaProperty(dst, mp))
                    Object.RemoveMetaProperty(dst, mp);
            }
        }
    }

    function OnTurnOn() { HandleState(true); }
    function OnTurnOff() { HandleState(false); }
}

T2_CARRY_ITEMS <- {
    SpeedPotion = "SpeedPotion",
    AirPotion = "AirPotion",
    HealingPotion = "HealingPotion",
    InvisiPotion = "InvisiPotion",
    SlowFall = "SlowFallPotion",
    Flare = "Flare",
    broadhead = "broadhead",
    waterarr = "water",
    firearr = "firearr",
    noisemaker = "noise",
    EarthArrow = "EarthArrow",
    GasArrow = "GasArrow",
    RopeArrow = "RopeArrow",
    VineArrow = "VineArrow",
    Flashbomb = "Flashbomb",
    Flashmine = "FlashMine",
    Mine = "Mine",
    GasMine = "GasMine",
    CamGrenade = "CameraGrenade",
    expcharge = "ExplosiveCharge",
    FrogEgg = "FrogEgg",
    HolyH2O = "HolyH2O"
};

class T2FPlayerTally extends SqRootScript
{
    function TallyContainer(containerObj, counts)
    {
        if (!Object.Exists(containerObj))
            return;
        foreach (l in Link.GetAll("Contains", containerObj))
        {
            local item = LinkDest(l);
            if (!Object.Exists(item))
                continue;

            local key = null;
            if (Object.InheritsFrom(item, "VineArrow"))
                key = "VineArrow";
            else if (Property.Possessed(item, "CombineType"))
                key = Property.Get(item, "CombineType");

            if (key != null && (key in T2_CARRY_ITEMS))
            {
                local qty = Property.Possessed(item, "StackCount") ? Property.Get(item, "StackCount") : 1;
                if (!(key in counts))
                    counts[key] <- 0;
                counts[key] += qty;
            }
            TallyContainer(item, counts);
        }
    }

    function OnSim()
    {
        if (message().starting)
            return;
        local player = Object.Named("Player");
        if (player == 0 || !Object.Exists(player))
            return;

        local counts = {};
        foreach (k, _ in T2_CARRY_ITEMS)
            counts[k] <- 0;
        TallyContainer(player, counts);

        foreach (k, qty in counts)
            Quest.Set("CarryInv" + k, qty, eQuestDataType.kQuestDataCampaign);

        local loot = Quest.Get("Loot");
        if (loot == null)
            loot = Quest.Get("total_loot");
        if (loot != null)
        {
            Quest.Set("total_loot", loot, eQuestDataType.kQuestDataCampaign);
            Quest.Set("T2PrevLoot", loot, eQuestDataType.kQuestDataCampaign);
        }
    }
}

class PlayerTally extends T2FPlayerTally {}

class T2FLoadup extends SqRootScript
{
    function OnSim()
    {
        if (!message().starting)
            return;
        if (IsDataSet("LoadedUp"))
            return;
        SetData("LoadedUp", 1);

        local player = Object.Named("Player");
        if (player == 0 || !Object.Exists(player))
            return;

        foreach (k, archName in T2_CARRY_ITEMS)
        {
            local qk = "CarryInv" + k;
            local qty = Quest.Get(qk);
            if (qty == null || qty <= 0)
                continue;
            Quest.Set(qk, 0, eQuestDataType.kQuestDataCampaign);

            local arch = Object.Named(archName);
            if (arch == 0 || !Object.Exists(arch))
                continue;

            // Merge into existing stack if stackable, else spawn individual items.
            local merged = false;
            foreach (l in Link.GetAll("Contains", player))
            {
                local cur = LinkDest(l);
                if (Object.InheritsFrom(cur, arch) && Property.Possessed(cur, "StackCount"))
                {
                    if (k == "RopeArrow" && Object.InheritsFrom(cur, "VineArrow"))
                        continue;
                    Container.StackAdd(cur, qty);
                    merged = true;
                    break;
                }
            }
            if (!merged)
            {
                local created = Object.BeginCreate(arch);
                if (Property.Possessed(created, "StackCount"))
                    Property.SetSimple(created, "StackCount", qty);
                Object.EndCreate(created);
                Container.Add(created, player);
                if (!Property.Possessed(created, "StackCount") && qty > 1)
                {
                    for (local i = 1; i < qty; i++)
                    {
                        local extra = Object.Create(arch);
                        Container.Add(extra, player);
                    }
                }
            }
        }
    }
}

class Loadup extends T2FLoadup {}
