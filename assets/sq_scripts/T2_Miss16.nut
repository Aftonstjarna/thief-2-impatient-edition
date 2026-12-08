// Mission 16: Sabotage at Soulforge Scripts for Thief II (Thief1Remastered Engine 4.9)
// (HealingWaterFont is loaded natively via #script "miss11")

class Karras extends SqRootScript
{
    function OnTurnOn() { Link.BroadcastOnAllLinks(self, "TurnOn", "ControlDevice"); }
    function OnTurnOff() { Link.BroadcastOnAllLinks(self, "TurnOff", "ControlDevice"); }
}

class Socket extends SqRootScript
{
    function OnNowUnlocked()
    {
        Quest.Set("goal_state_2", 1, 0);
    }
}

class AntennaManager extends SqRootScript
{
    function UpdateAntennas()
    {
        local active = 0;
        foreach (lnk in Link.GetAll("~ControlDevice", self))
        {
            local sw = LinkDest(lnk);
            if (sw != 0 && Object.Exists(sw) && Property.Possessed(sw, "StTweqJoints") &&
                Property.Get(sw, "StTweqJoints", "AnimS").tointeger() == 0)
            {
                active++;
            }
        }

        local diff = Quest.Get("difficulty");
        local req = (diff == 2) ? Quest.Get("num_antenna_exp")
                  : (diff == 1 ? Quest.Get("num_antenna_hard") : Quest.Get("num_antenna_norm"));

        local state = (active >= req) ? 1 : 0;
        Quest.Set("goal_state_3", state, 0);
        Quest.Set("goal_state_4", state, 0);
        Quest.Set("goal_state_5", state, 0);

        local relay = Object.Named("AntVORelay");
        if (relay != 0 && Object.Exists(relay))
            PostMessage(relay, "TurnOn");
    }

    function OnTurnOn() { UpdateAntennas(); }
    function OnTurnOff() { UpdateAntennas(); }
}

class BotStationManager extends SqRootScript
{
    function OnTurnOn()
    {
        local doorArch = Object.Named("Door");
        local botArch = Object.Named("Robot");
        local doorPosted = false;

        foreach (lnk in Link.GetAll("ScriptParams", self))
        {
            local dst = LinkDest(lnk);
            if (dst == 0 || !Object.Exists(dst))
                continue;
            if (!doorPosted && doorArch != 0 && Object.InheritsFrom(dst, doorArch))
            {
                PostMessage(dst, "TurnOn");
                doorPosted = true;
            }
            if (botArch != 0 && Object.InheritsFrom(dst, botArch))
                PostMessage(dst, "TurnOn");
        }
    }
}

class BotStationBot extends SqRootScript
{
    function GetDest()
    {
        if (Link.AnyExist("ControlDevice", self))
            return LinkDest(Link.GetOne("ControlDevice", self));
        return 0;
    }

    function GetAlertClampTime()
    {
        if (Property.Possessed(self, "ScriptTiming"))
        {
            local t = Property.Get(self, "ScriptTiming").tofloat();
            if (t > 0.0)
                return t;
        }
        return 60.0;
    }

    function OnTurnOn()
    {
        if (Property.Possessed(self, "AI_Mode") && Property.Get(self, "AI_Mode").tointeger() != 5)
            Property.SetSimple(self, "AI_Mode", 3);
        Property.Set(self, "AI_AlertCap", "Min level", 3);
        SetOneShotTimer("DeclampAlert", GetAlertClampTime());

        local dest = GetDest();
        if (dest == 0)
            dest = Object.Named("Player");
        if (dest != 0)
            AI.MakeGotoObjLoc(self, dest, eAIScriptSpeed.kFast, eAIActionPriority.kHighPriorityAction);
    }

    function OnTimer()
    {
        if (message().name == "DeclampAlert")
            Property.Set(self, "AI_AlertCap", "Min level", 0);
    }

    function OnObjActResult()
    {
        if (!Link.AnyExist("~ScriptParams", self))
            return;
        local param = LinkTools.LinkGetData(Link.GetOne("~ScriptParams", self), "").tostring();
        if (param == "")
            return;
        local dest = GetDest();
        if (dest == 0)
            dest = Object.Named("Player");
        if (message().action == 1 && message().result == 0 && message().target == dest && param.tolower() == "patrol")
            Property.SetSimple(self, "AI_Patrol", 1);
    }
}

class LoudspeakerRelay extends SqRootScript
{
    function IsIntroName(name)
    {
        return name.len() == 8 && name.slice(0, 7).tolower() == "kar1601";
    }

    function IsAttackSchema(schema)
    {
        local atk = Object.Named("KarrasAttack");
        return atk != 0 && Link.AnyExist("ScriptParams", atk, schema);
    }

    function PlayIntro(schema)
    {
        local player = Object.Named("Player");
        if (!player)
            return 0;
        local listener = Object.Position(player);
        local speakers = [];
        foreach (lnk in Link.GetAll("ControlDevice", self))
        {
            local speaker = LinkDest(lnk);
            if (speaker != 0 && Object.Exists(speaker))
                speakers.append({ id = speaker, distance = (Object.Position(speaker) - listener).Length() });
        }
        local name = Object.GetName(schema);
        speakers.sort(@(a, b) a.distance <=> b.distance);
        foreach (speaker in speakers)
        {
            if (Sound.PlaySchemaAtObject(self, name, speaker.id))
                return 1;
        }
        return 0;
    }

    function PlayBroadcast(schema)
    {
        local count = 0;
        foreach (lnk in Link.GetAll("ControlDevice", self))
        {
            local dst = LinkDest(lnk);
            if (dst != 0 && Object.Exists(dst) && Sound.PlaySchemaAtObject(self, schema, dst))
                count++;
        }
        return count;
    }

    function StartSchema(schemaObj)
    {
        if (schemaObj == 0 || !Object.Exists(schemaObj))
            return;

        local attack = IsAttackSchema(schemaObj);
        if (IsDataSet("CurrentSchema"))
        {
            local previous = GetData("CurrentSchema");
            if (attack || IsAttackSchema(previous))
                return;
            ClearData("CurrentSchema");
            ClearData("SchemaCount");
            local oldName = Object.GetName(previous);
            foreach (lnk in Link.GetAll("ControlDevice", self))
            {
                local dst = LinkDest(lnk);
                if (dst != 0 && Object.Exists(dst))
                    Sound.HaltSchema(dst, oldName, self);
            }
        }

        local name = Object.GetName(schemaObj);
        local intro = IsIntroName(name);
        if (intro || Object.InheritsFrom(schemaObj, "KARRAS_SCRIPTED"))
            T2BufferSpeechSchema(schemaObj, "KARRAS_SCRIPTED");

        local count = intro ? PlayIntro(schemaObj) : PlayBroadcast(schemaObj);
        if (count > 0)
        {
            SetData("CurrentSchema", schemaObj);
            SetData("SchemaCount", count);
        }
    }

    function OnMessage()
    {
        if (message().message.tolower() == "playschema")
            StartSchema(message().data.tointeger());
    }

    function OnSchemaDone()
    {
        if (!IsDataSet("CurrentSchema"))
            return;
        local schema = GetData("CurrentSchema");
        if (message().name.tolower() != Object.GetName(schema).tolower())
            return;

        local remaining = (IsDataSet("SchemaCount") ? GetData("SchemaCount").tointeger() : 1) - 1;
        if (remaining > 0)
        {
            SetData("SchemaCount", remaining);
            return;
        }
        ClearData("CurrentSchema");
        ClearData("SchemaCount");

        local next = Link.GetOne("ScriptParams", schema);
        if (next)
            PostMessage(self, "PlaySchema", LinkDest(next));
    }
}

class BroadcastSchemaListNoRep extends SqRootScript
{
    function ScheduleNext(baseDelay)
    {
        local delay = Data.RandInt(80, 120).tofloat() * baseDelay.tofloat() / 100.0;
        SetOneShotTimer("FireSchema", delay);
    }

    function OnSim()
    {
        if (message().starting && Property.Possessed(self, "ScriptTiming"))
        {
            local baseDelay = Property.Get(self, "ScriptTiming").tointeger();
            SetData("SchemaDelay", baseDelay);
            if (baseDelay > 0)
                ScheduleNext(baseDelay);
        }
    }

    function OnTimer()
    {
        if (message().name != "FireSchema")
            return;
        local baseDelay = IsDataSet("SchemaDelay") ? GetData("SchemaDelay").tointeger() : 0;
        if (baseDelay != 0)
        {
            ScheduleNext(baseDelay);
            PostMessage(self, "TurnOn");
            Link.BroadcastOnAllLinks(self, "TurnOn", "ControlDevice");
        }
    }

    function OnTurnOn()
    {
        if (!Link.AnyExist("ScriptParams", self))
            return;
        local avail = [];
        local all = [];
        foreach (lnk in Link.GetAll("ScriptParams", self))
        {
            all.append(lnk);
            if (LinkTools.LinkGetData(lnk, "").tointeger() != 1)
                avail.append(lnk);
        }
        if (avail.len() == 0)
        {
            foreach (lnk in all)
            {
                LinkTools.LinkSetData(lnk, "", 0);
                avail.append(lnk);
            }
        }
        if (avail.len() == 0)
            return;

        local pick = avail[Data.RandInt(1, avail.len()) - 1];
        LinkTools.LinkSetData(pick, "", 1);
        local relay = Object.Named("LoudspeakerRelay");
        if (relay != 0 && Object.Exists(relay))
            PostMessage(relay, "PlaySchema", LinkDest(pick));
    }
}

class TrapDelayer extends SqRootScript
{
    function QueueMsg(msgName)
    {
        local delay = Property.Possessed(self, "ScriptTiming") ? Property.Get(self, "ScriptTiming").tofloat() : 5.0;
        SetOneShotTimer("Delay", delay, msgName);
    }

    function OnTurnOn() { QueueMsg("TurnOn"); }
    function OnTurnOff() { QueueMsg("TurnOff"); }

    function OnTimer()
    {
        if (message().name == "Delay")
            Link.BroadcastOnAllLinks(self, message().data.tostring(), "ControlDevice");
    }
}

class OnOffFlame extends SqRootScript
{
    function OnTurnOn()
    {
        Property.SetSimple(self, "HasRefs", 1);
        local mp = Object.Named("LowPeriodHeatSource");
        if (mp != 0 && !Object.HasMetaProperty(self, mp))
            Object.AddMetaProperty(self, mp);
    }

    function OnTurnOff()
    {
        Property.SetSimple(self, "HasRefs", 0);
        local mp = Object.Named("LowPeriodHeatSource");
        if (mp != 0 && Object.HasMetaProperty(self, mp))
            Object.RemoveMetaProperty(self, mp);
    }
}

class TrapAddMetaProp extends SqRootScript
{
    function OnTurnOn()
    {
        if (!Link.AnyExist("ScriptParams", self))
            return;
        local mp = LinkDest(Link.GetOne("ScriptParams", self));
        if (mp == 0 || !Object.Exists(mp))
            return;
        foreach (lnk in Link.GetAll("ControlDevice", self))
        {
            local dst = LinkDest(lnk);
            if (dst != 0 && Object.Exists(dst) && !Object.HasMetaProperty(dst, mp))
                Object.AddMetaProperty(dst, mp);
        }
    }
}

class RenewableResource extends SqRootScript
{
    function GetPingTime()
    {
        return Property.Possessed(self, "ScriptTiming") ? Property.Get(self, "ScriptTiming").tofloat() : 180.0;
    }

    function GetArch()
    {
        if (Link.AnyExist("ScriptParams", self))
            return LinkDest(Link.GetOne("ScriptParams", self));
        return 0;
    }

    function EquivalentArrow(arch)
    {
        if (Object.InheritsFrom(arch, "WaterCrystal"))
            return Object.Named("water");
        if (Object.InheritsFrom(arch, "FireCrystal"))
            return Object.Named("firearr");
        if (Object.InheritsFrom(arch, "AirCrystal"))
            return Object.Named("GasArrow");
        if (Object.InheritsFrom(arch, "EarthCrystal"))
            return Object.Named("EarthArrow");
        return 0;
    }

    function ShouldRespawn()
    {
        if (!Link.AnyExist("ScriptParams", self))
            return false;
        local source = Link.GetOne("ScriptParams", self);
        local limit = LinkTools.LinkGetData(source, "");
        if (typeof limit != "string" || limit == "" || limit.tointeger() <= 0)
            return false;

        local arch = LinkDest(source);
        if (arch == 0)
            return false;
        local invAlt = EquivalentArrow(arch);
        local player = Object.Named("Player");
        local total = 0;
        if (player != 0)
        {
            foreach (lnk in Link.GetAll("Contains", player))
            {
                local item = LinkDest(lnk);
                if (Object.InheritsFrom(item, arch) || (invAlt != 0 && Object.InheritsFrom(item, invAlt)))
                    total += Property.Possessed(item, "StackCount") ? Property.Get(item, "StackCount").tointeger() : 1;
            }
        }
        return limit.tointeger() > total;
    }

    function SpawnItem()
    {
        local arch = GetArch();
        if (arch == 0 || !Object.Exists(arch))
            return;
        local obj = Object.BeginCreate(arch);
        if (obj == 0)
            return;

        if (!Property.Possessed(obj, "Scripts"))
        {
            Property.Add(obj, "Scripts");
            Property.Set(obj, "Scripts", "Script 0", "TrigWorldFrob");
            Property.Set(obj, "Scripts", "Script 1", "");
            Property.Set(obj, "Scripts", "Script 2", "");
            Property.Set(obj, "Scripts", "Script 3", "");
        }
        else
        {
            for (local i = 0; i < 4; i++)
            {
                local fld = "Script " + i;
                local s = Property.Get(obj, "Scripts", fld).tostring();
                if (s == "TrigWorldFrob")
                    break;
                if (s == "")
                {
                    Property.Set(obj, "Scripts", fld, "TrigWorldFrob");
                    break;
                }
            }
        }

        if (Property.Possessed(obj, "PhysInitVel"))
            Property.Remove(obj, "PhysInitVel");
        if (Property.Possessed(obj, "PhysType"))
            Property.Remove(obj, "PhysType");
        Object.Teleport(obj, vector(0, 0, 0), vector(0, 0, 0), self);
        Link.Create("ControlDevice", obj, self);
        Object.EndCreate(obj);
    }

    function OnSim()
    {
        if (message().starting)
        {
            SetOneShotTimer("Ping", GetPingTime());
            SpawnItem();
        }
    }

    function OnTurnOn()
    {
        if (message().from != 0)
            Link.DestroyMany("ControlDevice", message().from, self);
    }

    function OnTimer()
    {
        if (message().name != "Ping")
            return;
        if (!Link.AnyExist("~ControlDevice", self) && ShouldRespawn())
            SpawnItem();
        SetOneShotTimer("Ping", GetPingTime());
    }
}

class MachineSlot extends SqRootScript
{
    function OnBeginScript()
    {
        Physics.SubscribeMsg(self, ePhysScriptMsgType.kContactMsg);
    }

    function OnEndScript()
    {
        Physics.UnsubscribeMsg(self, ePhysScriptMsgType.kContactMsg);
    }

    function NotifySlot(msgName)
    {
        local item = message().contactObj;
        if (item <= 0)
            return;
        foreach (lnk in Link.GetAll("ScriptParams", self))
        {
            local slotStr = LinkTools.LinkGetData(lnk, "");
            if (slotStr != "1" && slotStr != "2")
                continue;
            local dst = LinkDest(lnk);
            if (dst != 0 && Object.Exists(dst))
                PostMessage(dst, msgName, item, slotStr.tointeger());
        }
    }

    function OnPhysContactCreate() { NotifySlot("Enter"); }
    function OnPhysContactDestroy() { NotifySlot("Exit"); }
}

class TransmogrifyMachine extends SqRootScript
{
    function OutputObject(obj, outSlotNum)
    {
        if (obj == 0 || !Object.Exists(obj))
            return;
        if (Object.InheritsFrom(obj, "Flashbomb") && Property.Possessed(obj, "PhysType"))
            Property.Remove(obj, "PhysType");
        local marker = 0;
        foreach (lnk in Link.GetAll("ScriptParams", self))
        {
            if (LinkTools.LinkGetData(lnk, "").tointeger() == outSlotNum)
            {
                marker = LinkDest(lnk);
                break;
            }
        }
        if (marker == 0 || !Object.Exists(marker))
            return;
        Object.Teleport(obj, vector(0, 0, 0), vector(0, 0, 0), marker);
        if (Physics.HasPhysics(obj))
            Physics.SetVelocity(obj, vector(0.0, 0.0, 0.1));
    }

    function OnTurnOn() { OnActivate(); }

    function OnMessage()
    {
        local m = message().message.tolower();
        if (m == "enter")
            OnEnter(message().data.tointeger(), message().data2.tointeger());
        else if (m == "exit")
            OnExit(message().data.tointeger(), message().data2.tointeger());
    }

    function OnActivate() {}
    function OnEnter(obj, slot) {}
    function OnExit(obj, slot) {}
}

class BellowingMachine extends TransmogrifyMachine
{
    function OnEnter(obj, slot)
    {
        if (obj == 0 || !Object.Exists(obj))
            return;
        local out = 0;
        if (Object.InheritsFrom(obj, "HIPStage0"))
        {
            local arch = Object.Named("HIPStage1");
            if (arch != 0)
                out = Object.Create(arch);
            Object.Destroy(obj);
        }
        else if (Object.InheritsFrom(obj, "FluxSpheroid"))
        {
            local c = IsDataSet("Extra1Count") ? GetData("Extra1Count").tointeger() : 0;
            SetData("Extra1Count", c + 1);
            Object.Destroy(obj);
        }
        else if (Object.InheritsFrom(obj, "BantamNode"))
        {
            local c = IsDataSet("Extra2Count") ? GetData("Extra2Count").tointeger() : 0;
            SetData("Extra2Count", c + 1);
            Object.Destroy(obj);
        }
        else
        {
            out = obj;
        }

        local e1 = IsDataSet("Extra1Count") ? GetData("Extra1Count").tointeger() : 0;
        local e2 = IsDataSet("Extra2Count") ? GetData("Extra2Count").tointeger() : 0;
        if (out == 0 && e1 > 0 && e2 > 0)
        {
            local arch = Object.Named("CameraGrenade");
            if (arch != 0)
                out = Object.Create(arch);
            SetData("Extra1Count", e1 - 1);
            SetData("Extra2Count", e2 - 1);
        }
        OutputObject(out, 1);
    }
}

class RollingMachine extends TransmogrifyMachine
{
    function OnEnter(obj, slot)
    {
        if (slot == 1 && (!IsDataSet("InputObj1") || GetData("InputObj1").tointeger() == 0))
            SetData("InputObj1", obj);
        else if (slot == 2 && (!IsDataSet("InputObj2") || GetData("InputObj2").tointeger() == 0))
            SetData("InputObj2", obj);
    }

    function OnExit(obj, slot)
    {
        if (slot == 1 && IsDataSet("InputObj1") && GetData("InputObj1").tointeger() == obj)
            SetData("InputObj1", 0);
        else if (slot == 2 && IsDataSet("InputObj2") && GetData("InputObj2").tointeger() == obj)
            SetData("InputObj2", 0);
    }

    function OnActivate()
    {
        local in1 = IsDataSet("InputObj1") ? GetData("InputObj1").tointeger() : 0;
        local in2 = IsDataSet("InputObj2") ? GetData("InputObj2").tointeger() : 0;
        local out = 0;

        if (in1 != 0 && in2 != 0 && Object.Exists(in1) && Object.Exists(in2))
        {
            if (Object.InheritsFrom(in1, "HIPStage1") && Object.InheritsFrom(in2, "PlateO'Metal"))
                out = Object.Create(Object.Named("HIPStage2"));
            else if (Object.InheritsFrom(in1, "FlareMixture") && Object.InheritsFrom(in2, "PlateO'Metal"))
                out = Object.Create(Object.Named("Flare"));
            else if (Object.InheritsFrom(in1, "CombatBotBoiler") && Object.InheritsFrom(in2, "PlateO'Metal"))
            {
                local c = (IsDataSet("Extra3Count") ? GetData("Extra3Count").tointeger() : 0) + 1;
                if (c >= 5)
                {
                    out = Object.Create(Object.Named("QuoteList"));
                    SetData("Extra3Count", c - 5);
                }
                else
                {
                    SetData("Extra3Count", c);
                }
            }
            else
                out = in1;

            if (out != in1)
            {
                Object.Destroy(in1);
                Object.Destroy(in2);
                SetData("InputObj1", 0);
                SetData("InputObj2", 0);
            }
        }
        else
        {
            out = in1;
        }
        OutputObject(out, 1);
    }
}

class SealingMachine extends TransmogrifyMachine
{
    function OnEnter(obj, slot)
    {
        if (slot == 1 && (!IsDataSet("InputObj1") || GetData("InputObj1").tointeger() == 0))
            SetData("InputObj1", obj);
        else if (slot == 2 && (!IsDataSet("InputObj2") || GetData("InputObj2").tointeger() == 0))
            SetData("InputObj2", obj);
    }

    function OnExit(obj, slot)
    {
        if (slot == 1 && IsDataSet("InputObj1") && GetData("InputObj1").tointeger() == obj)
            SetData("InputObj1", 0);
        else if (slot == 2 && IsDataSet("InputObj2") && GetData("InputObj2").tointeger() == obj)
            SetData("InputObj2", 0);
    }

    function OnActivate()
    {
        local in1 = IsDataSet("InputObj1") ? GetData("InputObj1").tointeger() : 0;
        local in2 = IsDataSet("InputObj2") ? GetData("InputObj2").tointeger() : 0;
        local out1 = 0;
        local out2 = 0;

        if (in1 != 0 && in2 != 0 && Object.Exists(in1) && Object.Exists(in2))
        {
            if ((Object.InheritsFrom(in1, "HIPStage2") && Object.InheritsFrom(in2, "RegRound")) ||
                (Object.InheritsFrom(in2, "HIPStage2") && Object.InheritsFrom(in1, "RegRound")))
            {
                out1 = Object.Create(Object.Named("HIPStage3"));
            }
            else if ((Object.InheritsFrom(in1, "MineBulb") && Object.InheritsFrom(in2, "PlateO'Metal")) ||
                     (Object.InheritsFrom(in2, "MineBulb") && Object.InheritsFrom(in1, "PlateO'Metal")))
            {
                out1 = Object.Create(Object.Named("Mine"));
            }
            else if (Object.InheritsFrom(in1, "MineBulb") && Object.InheritsFrom(in2, "BantamNode"))
            {
                out1 = Object.Create(Object.Named("ExplosiveCharge"));
                local sec3 = Object.Named("ManufactureSecret3");
                if (sec3 != 0)
                    PostMessage(sec3, "TurnOn");
            }
            else
            {
                out1 = in1;
                out2 = in2;
            }

            if (out1 != in1)
            {
                Object.Destroy(in1);
                Object.Destroy(in2);
                SetData("InputObj1", 0);
                SetData("InputObj2", 0);
            }
        }
        else
        {
            out1 = in1;
            out2 = in2;
        }
        OutputObject(out1, 1);
        OutputObject(out2, 2);
    }
}

class LinkingMachine extends TransmogrifyMachine
{
    function OnEnter(obj, slot)
    {
        if (obj == 0 || !Object.Exists(obj))
            return;
        if (Object.InheritsFrom(obj, "InvGauge"))
        {
            local c = IsDataSet("Extra1Count") ? GetData("Extra1Count").tointeger() : 0;
            SetData("Extra1Count", c + 1);
            Object.Destroy(obj);
        }
        else if (Object.InheritsFrom(obj, "BantamNode"))
        {
            local c = IsDataSet("Extra2Count") ? GetData("Extra2Count").tointeger() : 0;
            SetData("Extra2Count", c + 1);
            Object.Destroy(obj);
        }
        else
        {
            OutputObject(obj, 1);
        }
    }

    function OnActivate()
    {
        local e1 = IsDataSet("Extra1Count") ? GetData("Extra1Count").tointeger() : 0;
        local e2 = IsDataSet("Extra2Count") ? GetData("Extra2Count").tointeger() : 0;
        if (e1 > 0 && e2 > 0)
        {
            SetData("Extra1Count", e1 - 1);
            SetData("Extra2Count", e2 - 1);
            OutputObject(Object.Create(Object.Named("RegRound")), 1);
        }
    }
}

class FusingMachine extends TransmogrifyMachine
{
    function OnEnter(obj, slot)
    {
        if (obj == 0 || !Object.Exists(obj))
            return;
        if (Object.InheritsFrom(obj, "HIPStage3"))
        {
            if (!IsDataSet("InputObj") || GetData("InputObj").tointeger() == 0)
                SetData("InputObj", obj);
        }
        else if (Object.InheritsFrom(obj, "AcidMixture"))
        {
            SetData("Extra1Count", (IsDataSet("Extra1Count") ? GetData("Extra1Count").tointeger() : 0) + 1);
            Object.Destroy(obj);
        }
        else if (Object.InheritsFrom(obj, "WireSpool"))
        {
            SetData("Extra2Count", (IsDataSet("Extra2Count") ? GetData("Extra2Count").tointeger() : 0) + 1);
            Object.Destroy(obj);
        }
        else if (Object.InheritsFrom(obj, "PlateO'Metal"))
        {
            SetData("Extra3Count", (IsDataSet("Extra3Count") ? GetData("Extra3Count").tointeger() : 0) + 1);
            Object.Destroy(obj);
        }
        else if (Object.InheritsFrom(obj, "FluxSpheroid"))
        {
            SetData("Extra4Count", (IsDataSet("Extra4Count") ? GetData("Extra4Count").tointeger() : 0) + 1);
            Object.Destroy(obj);
        }
        else
        {
            OutputObject(obj, 2);
        }
    }

    function OnActivate()
    {
        local inObj = IsDataSet("InputObj") ? GetData("InputObj").tointeger() : 0;
        local out = 0;

        if (inObj != 0 && Object.Exists(inObj) && Object.InheritsFrom(inObj, "HIPStage3"))
        {
            Object.Destroy(inObj);
            SetData("InputObj", 0);
            Quest.Set("goal_state_1", 1, 0);
            out = Object.Create(Object.Named("HomingIntact"));
        }
        else
        {
            local e1 = IsDataSet("Extra1Count") ? GetData("Extra1Count").tointeger() : 0;
            local e2 = IsDataSet("Extra2Count") ? GetData("Extra2Count").tointeger() : 0;
            local e3 = IsDataSet("Extra3Count") ? GetData("Extra3Count").tointeger() : 0;
            local e4 = IsDataSet("Extra4Count") ? GetData("Extra4Count").tointeger() : 0;

            if (e1 > 0 && e2 > 0)
            {
                out = Object.Create(Object.Named("FluxSpheroid"));
                SetData("Extra1Count", e1 - 1);
                SetData("Extra2Count", e2 - 1);
            }
            else if (e3 > 0 && e4 > 0)
            {
                out = Object.Create(Object.Named("Flashbomb"));
                local sec2 = Object.Named("ManufactureSecret2");
                if (sec2 != 0)
                    PostMessage(sec2, "TurnOn");
                SetData("Extra3Count", e3 - 1);
                SetData("Extra4Count", e4 - 1);
            }
        }
        OutputObject(out, 1);
    }
}

class AmalgMachine extends TransmogrifyMachine
{
    function OnEnter(obj, slot)
    {
        if (obj == 0 || !Object.Exists(obj))
            return;
        if (Object.InheritsFrom(obj, "IronChassis"))
        {
            Object.Destroy(obj);
            SetData("Extra1Count", (IsDataSet("Extra1Count") ? GetData("Extra1Count").tointeger() : 0) + 1);
        }
        else if (Object.InheritsFrom(obj, "QuickLimeMixture"))
        {
            Object.Destroy(obj);
            SetData("Extra2Count", (IsDataSet("Extra2Count") ? GetData("Extra2Count").tointeger() : 0) + 1);
        }
        else if (Object.InheritsFrom(obj, "AcidMixture"))
        {
            Object.Destroy(obj);
            SetData("Extra3Count", (IsDataSet("Extra3Count") ? GetData("Extra3Count").tointeger() : 0) + 1);
        }
        else if (Object.InheritsFrom(obj, "FlareMixture"))
        {
            Object.Destroy(obj);
            SetData("Extra4Count", (IsDataSet("Extra4Count") ? GetData("Extra4Count").tointeger() : 0) + 1);
        }
        else
        {
            OutputObject(obj, 1);
        }
    }

    function OnActivate()
    {
        local e1 = IsDataSet("Extra1Count") ? GetData("Extra1Count").tointeger() : 0;
        local e2 = IsDataSet("Extra2Count") ? GetData("Extra2Count").tointeger() : 0;
        local e3 = IsDataSet("Extra3Count") ? GetData("Extra3Count").tointeger() : 0;
        local e4 = IsDataSet("Extra4Count") ? GetData("Extra4Count").tointeger() : 0;

        if (e1 > 0 && e2 > 0)
        {
            OutputObject(Object.Create(Object.Named("MineBulb")), 1);
            SetData("Extra1Count", e1 - 1);
            SetData("Extra2Count", e2 - 1);
        }
        else if (e2 > 0 && e3 > 0)
        {
            OutputObject(Object.Create(Object.Named("FlareMixture")), 1);
            SetData("Extra2Count", e2 - 1);
            SetData("Extra3Count", e3 - 1);
        }
        else if (e1 > 0 && e4 > 0)
        {
            local sec1 = Object.Named("ManufactureSecret1");
            if (sec1 != 0)
                PostMessage(sec1, "TurnOn");
            OutputObject(Object.Create(Object.Named("FlashMine")), 1);
            SetData("Extra1Count", e1 - 1);
            SetData("Extra4Count", e4 - 1);
        }
    }
}
