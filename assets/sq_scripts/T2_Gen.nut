// Phase 2: Shared Thief II dark.gam / gen.osm Squirrel re-implementations for Thief1Remastered.exe.
// Relies on shared TrapFlags/DesignNote helpers from T2_Fixes.nut.

print("[T2Gen] loaded\n");

// ============================================================================
// Shared Helpers
// ============================================================================

function T2GetTimingSec(oid, defaultSec)
{
    if (Property.Possessed(oid, "ScriptTiming"))
    {
        local ms = Property.Get(oid, "ScriptTiming");
        if (ms != null && ms > 0)
        {
            if (ms > 3600000)
                ms = 3600000;
            return ms.tofloat() / 1000.0;
        }
    }
    return defaultSec;
}

function T2TweqControl(oid, tweqType, doOp)
{
    if (!Object.Exists(oid))
        return;
    try {
        local r = ActReact.GetReactionNamed("tweq_control");
        if (r != 0)
        {
            ActReact.React(r, 1.0, oid, 0, tweqType, doOp);
            return;
        }
    } catch (e) {}

    // Direct property fallback for common Model / Joint tweqs
    if (tweqType == eTweqType.kTweqTypeModels && Property.Possessed(oid, "StTweqModels"))
    {
        if (doOp == eTweqDo.kTweqDoActivate || doOp == eTweqDo.kTweqDoForward)
            Property.Set(oid, "StTweqModels", "AnimS", 1);
        else if (doOp == eTweqDo.kTweqDoReverse)
            Property.Set(oid, "StTweqModels", "AnimS", 3);
        else if (doOp == eTweqDo.kTweqDoHalt)
            Property.Set(oid, "StTweqModels", "AnimS", 0);
    }
    else if (tweqType == eTweqType.kTweqTypeJoints && Property.Possessed(oid, "StTweqJoints"))
    {
        local v = (doOp == eTweqDo.kTweqDoHalt) ? 0 : ((doOp == eTweqDo.kTweqDoReverse) ? 3 : 1);
        Property.Set(oid, "StTweqJoints", "Joint1AnimS", v);
    }
}

function T2ConsumeStack(oid)
{
    if (!Object.Exists(oid))
        return;
    if (Property.Possessed(oid, "StackCount"))
    {
        local cnt = Property.Get(oid, "StackCount");
        if (cnt > 1)
        {
            Property.SetSimple(oid, "StackCount", cnt - 1);
            return;
        }
    }
    Object.Destroy(oid);
}

function T2FindPlayer()
{
    return Object.Named("Player");
}

function T2DistSq(a, b)
{
    local d = a - b;
    return d.x * d.x + d.y * d.y + d.z * d.z;
}

function T2SetParticleGroupActive(oid, active)
{
    if (!Object.Exists(oid))
        return;
    try {
        PGroup.SetActive(oid, active);
    } catch (e) {}
    foreach (l in Link.GetAll("~ParticleAttachement", oid))
    {
        local p = LinkDest(l);
        if (Object.Exists(p))
        {
            try { PGroup.SetActive(p, active); } catch (e2) {}
        }
    }
}

function T2BroadcastSchema(oid, schema)
{
    if (schema != null && schema != "")
        Sound.PlaySchemaAtObject(oid, schema, oid);
}

function T2GetDifficulty()
{
    local d = Quest.Get("difficulty");
    if (d == null)
        d = Quest.Get("Difficulty");
    if (d == null || d < 0 || d > 3)
        d = 0;
    return d;
}

// ============================================================================
// A. Player Tools & Potions
// ============================================================================

class DeployVine extends SqRootScript
{
    function TryDeploy(hitObj)
    {
        if (IsDataSet("VineDeployed"))
            return;
        if (hitObj != 0 && Object.Exists(hitObj) && Property.Possessed(hitObj, "CanAttach"))
        {
            if (!Property.Get(hitObj, "CanAttach"))
                return;
        }
        if (DrkPowerups.ObjTryDeploy(self, "VineArrowVine"))
        {
            SetData("VineDeployed", 1);
            Object.Destroy(self);
            return;
        }
        // Fallback: if ObjTryDeploy failed on non-rope-surface, drop clump
        if (Object.Exists("VineClump"))
        {
            local clump = Object.Create("VineClump");
            Object.Teleport(clump, Object.Position(self), vector(0, 0, 0));
        }
        SetData("VineDeployed", 1);
        Object.Destroy(self);
    }

    function OnBeginScript()
    {
        Physics.SubscribeMsg(self, ePhysScriptMsgType.kCollisionMsg);
    }

    function OnEndScript()
    {
        Physics.UnsubscribeMsg(self, ePhysScriptMsgType.kCollisionMsg);
    }

    function OnPhysCollision()
    {
        local coll = 0;
        try { coll = message().collObj; } catch (e) {}
        TryDeploy(coll);
    }

    function OnSlain()
    {
        TryDeploy(0);
    }
}

class CamGrenade extends SqRootScript
{
    function OnBeginScript()
    {
        if (!IsDataSet("AmContained"))
        {
            local player = T2FindPlayer();
            local held = (player != 0 && Container.IsHeld(player, self));
            SetData("AmContained", held ? 1 : 0);
        }
    }

    function OnContained()
    {
        local ev = message().event;
        if (ev == 3)
        {
            // Removed / thrown from container
            SetData("AmContained", 0);
            Physics.SubscribeMsg(self, ePhysScriptMsgType.kCollisionMsg);
            SetOneShotTimer("velcheck", 0.25);
        }
        else if (ev == 2 || ev == 4)
        {
            SetData("AmContained", 1);
            ClearData("CamActive");
            Physics.UnsubscribeMsg(self, ePhysScriptMsgType.kCollisionMsg);
            ReturnCam();
        }
    }

    function ActivateCamera()
    {
        if (IsDataSet("CamActive") || !Object.Exists(self))
            return;
        if (IsDataSet("AmContained") && GetData("AmContained") == 1)
            return;
        SetData("CamActive", 1);
        Physics.UnsubscribeMsg(self, ePhysScriptMsgType.kCollisionMsg);
        Camera.DynamicAttach(self);
        T2BroadcastSchema(self, "camera_on");
    }

    function OnPhysCollision()
    {
        if (!IsDataSet("AmContained") || GetData("AmContained") == 0)
            SetOneShotTimer("velcheck", 0.15);
    }

    function OnTimer()
    {
        if (message().name != "velcheck")
            return;
        if (IsDataSet("AmContained") && GetData("AmContained") == 1)
            return;
        local vel = vector();
        Physics.GetVelocity(self, vel);
        local speedSq = vel.x * vel.x + vel.y * vel.y + vel.z * vel.z;
        if (speedSq < 0.25)
            ActivateCamera();
        else
            SetOneShotTimer("velcheck", 0.2);
    }

    function ReturnCam()
    {
        if (Camera.IsRemote() && Camera.GetCameraParent() == self)
            Camera.ForceCameraReturn();
    }

    function OnFrobWorldEnd() { ReturnCam(); }
    function OnSlain() { ReturnCam(); }
    function OnDestroy() { ReturnCam(); }
}

class CamReturn extends SqRootScript
{
    function CheckReturn()
    {
        if (Camera.IsRemote())
            Camera.ForceCameraReturn();
    }

    function OnDamage() { CheckReturn(); }
    function OnSlain() { CheckReturn(); }
    function OnFrobInvEnd() { CheckReturn(); }
}

class TimedPotion extends SqRootScript
{
    function OnFrobInvEnd()
    {
        if (Object.InheritsFrom(self, "HealingPotion"))
            return;

        local player = T2FindPlayer();
        if (player == 0 || !Object.Exists(player))
            return;

        Sound.PlaySchemaAmbient(player, "humgulp");
        PostMessage(player, "StartPotion", self);
        T2ConsumeStack(self);
    }
}

class InvisiPotion extends SqRootScript
{
    function OnFrobInvEnd()
    {
        local player = T2FindPlayer();
        if (player == 0 || !Object.Exists(player))
            return;

        Sound.PlaySchemaAmbient(player, "humgulp");
        if (Object.Exists("M-Invisible") && !Object.HasMetaProperty(player, "M-Invisible"))
            Object.AddMetaProperty(player, "M-Invisible");

        local dur = T2GetTimingSec(self, 20.0);
        PostMessage(player, "StartInvis", dur);
        T2ConsumeStack(self);
    }
}

class Invisible extends SqRootScript
{
    function SetInvis(enable)
    {
        if (enable)
        {
            if (Property.Possessed(self, "RenderAlpha"))
                SetData("OrigAlpha", Property.Get(self, "RenderAlpha"));
            Property.SetSimple(self, "RenderAlpha", 0.25);
            if (Property.Possessed(self, "AI_Visibility"))
            {
                Property.Set(self, "AI_Visibility", "Exposure rating", 0);
                Property.Set(self, "AI_Visibility", "Movement rating", 0);
            }
        }
        else
        {
            if (IsDataSet("OrigAlpha"))
            {
                Property.SetSimple(self, "RenderAlpha", GetData("OrigAlpha"));
                ClearData("OrigAlpha");
            }
            else if (Property.Possessed(self, "RenderAlpha"))
            {
                Property.SetSimple(self, "RenderAlpha", 1.0);
            }
        }
    }

    function EndInvis()
    {
        SetInvis(false);
        if (Object.Exists("M-Invisible") && Object.HasMetaProperty(self, "M-Invisible"))
            Object.RemoveMetaProperty(self, "M-Invisible");
    }

    function OnBeginScript()
    {
        SetInvis(true);
        SetOneShotTimer("EndPotion", 20.0);
    }

    function OnEndScript()
    {
        SetInvis(false);
    }

    function OnMessage()
    {
        if (message().message == "StartInvis")
        {
            local dur = 20.0;
            try { if (message().data > 0) dur = message().data.tofloat(); } catch (e) {}
            SetInvis(true);
            SetOneShotTimer("EndPotion", dur);
        }
    }

    function OnTimer()
    {
        if (message().name == "EndPotion")
            EndInvis();
    }

    function OnStartAttack() { EndInvis(); }
}

class LoGravPotion extends SqRootScript
{
    function OnFrobInvEnd()
    {
        local player = T2FindPlayer();
        if (player == 0 || !Object.Exists(player))
            return;

        Sound.PlaySchemaAmbient(player, "humgulp");
        local dur = T2GetTimingSec(self, 20.0);
        if (!IsDataSet("OrigGrav"))
            SetData("OrigGrav", Physics.GetGravity(player));
        local orig = GetData("OrigGrav");
        if (orig <= 0.0)
            orig = 1.0;
        Physics.SetGravity(player, orig * 0.25);

        // Detach restoration timer onto Player via delayed message
        PostMessage(player, "StartLoGrav", dur);
        T2ConsumeStack(self);
    }
}

class FlashMine extends SqRootScript
{
    function OnFrobInvEnd()
    {
        local player = T2FindPlayer();
        if (player == 0 || !Object.Exists(player))
            return;
        if (Object.Exists("ActiveFlashMine"))
        {
            local m = Object.Create("ActiveFlashMine");
            Object.Teleport(m, Object.Position(player), Object.Facing(player));
        }
        T2ConsumeStack(self);
    }
}

class ActiveFlashMine extends SqRootScript
{
    function DisarmedArchetype()
    {
        return "FlashMine";
    }

    function Detonate()
    {
        if (IsDataSet("Detonated"))
            return;
        SetData("Detonated", 1);
        Physics.UnsubscribeMsg(self, ePhysScriptMsgType.kCollisionMsg);

        if (Object.Exists("FlashSource"))
        {
            local fx = Object.Create("FlashSource");
            Object.Teleport(fx, Object.Position(self), vector(0, 0, 0));
        }
        DrkPowerups.TriggerWorldFlash(self);
        Object.Destroy(self);
    }

    function CheckProximity()
    {
        if (!IsDataSet("Armed") || IsDataSet("Detonated"))
            return;
        local myPos = Object.Position(self);
        local player = T2FindPlayer();
        if (player != 0 && Object.Exists(player) && T2DistSq(myPos, Object.Position(player)) < 20.25)
        {
            Detonate();
            return;
        }
        foreach (c in Object.GetDescendants("Creature"))
        {
            if (c != player && Object.Exists(c) && T2DistSq(myPos, Object.Position(c)) < 20.25)
            {
                if (!Property.Possessed(c, "AI_Mode") || Property.Get(c, "AI_Mode") != 5)
                {
                    Detonate();
                    return;
                }
            }
        }
        SetOneShotTimer("MineSensePing", 0.25);
    }

    function OnBeginScript()
    {
        if (!IsDataSet("Armed"))
        {
            T2BroadcastSchema(self, "mine_arming");
            SetOneShotTimer("ArmMine", 1.5);
        }
        else
            SetOneShotTimer("MineSensePing", 0.25);
        Physics.SubscribeMsg(self, ePhysScriptMsgType.kCollisionMsg);
    }

    function OnEndScript()
    {
        Physics.UnsubscribeMsg(self, ePhysScriptMsgType.kCollisionMsg);
    }

    function OnTimer()
    {
        local nm = message().name;
        if (nm == "ArmMine")
        {
            SetData("Armed", 1);
            T2BroadcastSchema(self, "mine_arm");
            CheckProximity();
        }
        else if (nm == "MineSensePing")
        {
            CheckProximity();
        }
    }

    function OnPhysCollision()
    {
        if (IsDataSet("Armed"))
            Detonate();
    }

    function OnFrobWorldEnd()
    {
        if (Locked.IsLocked(self) || IsDataSet("Detonated"))
            return;

        SetData("Detonated", 1);
        ClearData("Armed");
        Physics.UnsubscribeMsg(self, ePhysScriptMsgType.kCollisionMsg);
        T2BroadcastSchema(self, "mine_disarm");

        local arch = DisarmedArchetype();
        if (Object.Exists(arch))
        {
            local disarmed = Object.Create(arch);
            local frobber = 0;
            try { frobber = message().Frobber; } catch (e) {}
            if (frobber != 0 && Object.Exists(frobber))
                Container.Add(disarmed, frobber, 0, 1);
            else
                Object.Teleport(disarmed, Object.Position(self), Object.Facing(self));
        }
        Object.Destroy(self);
    }

    function OnSlain() { Detonate(); }
}

class ActiveGasMine extends ActiveFlashMine
{
    function DisarmedArchetype()
    {
        return "GasMine";
    }

    function Detonate()
    {
        if (IsDataSet("Detonated"))
            return;
        SetData("Detonated", 1);
        Physics.UnsubscribeMsg(self, ePhysScriptMsgType.kCollisionMsg);

        if (Object.Exists("GasArrPuff"))
        {
            local fx = Object.Create("GasArrPuff");
            Object.Teleport(fx, Object.Position(self), vector(0, 0, 0));
        }
        Object.Destroy(self);
    }
}

// ============================================================================
// B. Security, Cameras, Turrets & Robots
// ============================================================================

class CameraAlert extends SqRootScript
{
    deactivateOnSlain = true;

    function StopAwarenessTimer()
    {
        if (IsDataSet("AwarenessTimer"))
        {
            KillTimer(GetData("AwarenessTimer"));
            ClearData("AwarenessTimer");
        }
    }

    function ReleaseAlarm()
    {
        StopAwarenessTimer();
        ClearData("AlarmActive");
        BroadcastAlert(false);
    }

    function SetModel(index)
    {
        if (!Property.Possessed(self, "CfgTweqModels"))
            return;
        local model = Property.Get(self, "CfgTweqModels", "Model " + index);
        if (model != null && model != "")
            Property.SetSimple(self, "ModelName", model);
    }

    function BroadcastAlert(alerted)
    {
        local event = alerted ? "TurnOn" : "TurnOff";
        Link.BroadcastOnAllLinks(self, event, "ControlDevice");
        Link.BroadcastOnAllLinks(self, "CUSIC", "ControlDevice");
    }

    function UpdateAwareness()
    {
        if (Object.HasMetaProperty(self, "M-AI-Stasis"))
            return;

        local level = AI.GetAlertLevel(self);
        if (level != eAIScriptAlertLevel.kHighAlert)
        {
            if (IsDataSet("AlarmActive"))
            {
                ReleaseAlarm();
                SetModel(level + 1);
            }
            return;
        }

        local seconds = Property.Possessed(self, "ScriptTiming")
            ? (Property.Get(self, "ScriptTiming") + 500) / 1000
            : 20;
        local now = 0;
        try { now = message().time / 1000; } catch (e) { now = Engine.SimTime() / 1000; }
        local stale = [];
        foreach (link in Link.GetAll("AIAwareness", self))
        {
            if (!Object.InheritsFrom(LinkDest(link), "Avatar"))
                continue;
            local contact = LinkTools.LinkGetData(link, "Time Last Contact");
            if (contact != null && now - contact / 1000 > seconds)
                stale.append(link);
        }
        foreach (link in stale)
            Link.Destroy(link);

        if (!IsDataSet("AwarenessTimer"))
            SetData("AwarenessTimer", SetOneShotTimer("UpdateAwareness", 2.0));
    }

    function OnAlertness()
    {
        if (Object.HasMetaProperty(self, "M-AI-Stasis"))
            return;

        local level = message().level;
        if (level == eAIScriptAlertLevel.kHighAlert)
        {
            if (!IsDataSet("AlarmActive"))
            {
                SetData("AlarmActive", true);
                BroadcastAlert(true);
            }
            UpdateAwareness();
        }
        else if (message().oldLevel == eAIScriptAlertLevel.kHighAlert || IsDataSet("AlarmActive"))
        {
            ReleaseAlarm();
        }
        SetModel(level + 1);
    }

    function OnTimer()
    {
        if (message().name == "UpdateAwareness")
        {
            ClearData("AwarenessTimer");
            UpdateAwareness();
        }
    }

    function OnTurnOn()
    {
        if (!Object.HasMetaProperty(self, "M-AI-Stasis"))
            return;
        if (Property.Possessed(self, "AI_Mode") && Property.Get(self, "AI_Mode") == eAIMode.kAIM_Asleep)
            Property.SetSimple(self, "AI_Mode", eAIMode.kAIM_Normal);
        SetModel(1);
        Object.RemoveMetaProperty(self, "M-AI-Stasis");
        T2TweqControl(self, eTweqType.kTweqTypeJoints, eTweqDo.kTweqDoActivate);
        T2TweqControl(self, eTweqType.kTweqTypeModels, eTweqDo.kTweqDoActivate);
    }

    function OnTurnOff()
    {
        if (Object.HasMetaProperty(self, "M-AI-Stasis"))
            return;
        Object.AddMetaProperty(self, "M-AI-Stasis");
        StopAwarenessTimer();
        ClearData("AlarmActive");
        SetModel(5);
        Property.Set(self, "AI_Alertness", "Level", eAIScriptAlertLevel.kNoAlert);
        local awareness = [];
        foreach (link in Link.GetAll("AIAwareness", self))
            awareness.append(link);
        foreach (link in awareness)
            Link.Destroy(link);
        Property.SetSimple(self, "AI_Mode", eAIMode.kAIM_Asleep);
        T2TweqControl(self, eTweqType.kTweqTypeJoints, eTweqDo.kTweqDoHalt);
        T2TweqControl(self, eTweqType.kTweqTypeModels, eTweqDo.kTweqDoHalt);
        Sound.HaltSpeech(self);
        BroadcastAlert(false);
    }

    function OnSlain()
    {
        Sound.HaltSpeech(self);
        if (deactivateOnSlain)
        {
            SetModel(0);
            ReleaseAlarm();
        }
        else
        {
            StopAwarenessTimer();
            ClearData("AlarmActive");
        }
    }
}

class CameraAlert2 extends CameraAlert
{
    deactivateOnSlain = false;
}

class TurretAlert extends SqRootScript
{
    function SetAlertCap(level)
    {
        Property.Set(self, "AI_AlertCap", "Min level", level);
        Property.Set(self, "AI_AlertCap", "Max level", level);
    }

    function Sleep()
    {
        if (Property.Possessed(self, "AI_Mode") && Property.Get(self, "AI_Mode") != eAIMode.kAIM_Dead)
            Property.SetSimple(self, "AI_Mode", eAIMode.kAIM_Asleep);
        T2TweqControl(self, eTweqType.kTweqTypeJoints, eTweqDo.kTweqDoHalt);
    }

    function OnBeginScript()
    {
        if (!IsDataSet("Initialized"))
        {
            SetData("Initialized", true);
            Sleep();
        }
    }

    function OnTurnOn()
    {
        local source = message().from;
        if (source != 0 && !Link.AnyExist("ScriptParams", self, source))
            Link.Create("ScriptParams", self, source);

        SetAlertCap(eAIScriptAlertLevel.kHighAlert);
        if (Property.Possessed(self, "AI_Mode") && Property.Get(self, "AI_Mode") == eAIMode.kAIM_Asleep)
            Property.SetSimple(self, "AI_Mode", eAIMode.kAIM_Normal);
        T2TweqControl(self, eTweqType.kTweqTypeJoints, eTweqDo.kTweqDoActivate);
    }

    function OnTurnOff()
    {
        local source = message().from;
        if (source != 0)
        {
            local reqs = [];
            foreach (link in Link.GetAll("ScriptParams", self, source))
                reqs.append(link);
            foreach (link in reqs)
                Link.Destroy(link);
        }
        if (Link.AnyExist("ScriptParams", self))
            return;

        SetAlertCap(eAIScriptAlertLevel.kNoAlert);
        if (IsDataSet("SleepTimer"))
            KillTimer(GetData("SleepTimer"));
        SetData("SleepTimer", SetOneShotTimer("Sleep", 2.0));
    }

    function OnTimer()
    {
        if (message().name != "Sleep")
            return;
        ClearData("SleepTimer");
        if (Property.Possessed(self, "AI_AlertCap") &&
            Property.Get(self, "AI_AlertCap", "Max level") == eAIScriptAlertLevel.kNoAlert)
            Sleep();
    }

    function OnSlain()
    {
        if (IsDataSet("SleepTimer"))
        {
            KillTimer(GetData("SleepTimer"));
            ClearData("SleepTimer");
        }
        Sound.HaltSpeech(self);
    }
}

class SecurityDoor extends SqRootScript
{
    function OnSim()
    {
        if (message().starting && !IsDataSet("StartDoorState"))
            SetData("StartDoorState", Door.GetDoorState(self));
    }

    function OnTurnOn()
    {
        Door.CloseDoor(self);
        Property.SetSimple(self, "Locked", true);
    }

    function OnTurnOff()
    {
        Property.SetSimple(self, "Locked", false);
    }
}

class RobotSlayScript extends SqRootScript
{
    function OnSlain()
    {
        Sound.HaltSpeech(self);
        T2SetParticleGroupActive(self, false);

        if (IsDataSet("MyBoiler"))
        {
            local b = GetData("MyBoiler");
            if (Object.Exists(b))
                Object.Destroy(b);
            ClearData("MyBoiler");
        }
        foreach (l in Link.GetAll("~DetailAttachement", self))
        {
            local d = LinkDest(l);
            if (Object.Exists(d) && Object.InheritsFrom(d, "RobotBoiler"))
                Object.Destroy(d);
        }

        if (Property.Possessed(self, "AmbientHacked"))
            Property.Set(self, "AmbientHacked", "Flags", 1);
        if (Property.Possessed(self, "AI_Mode"))
            Property.SetSimple(self, "AI_Mode", 5);
    }
}

class RoboSteam extends SqRootScript
{
    function OnSim()
    {
        if (message().starting)
            SetOneShotTimer("SteamTimer", Data.RandInt(3, 7).tofloat());
    }

    function OnTimer()
    {
        if (message().name != "SteamTimer" || IsDataSet("SteamStopped"))
            return;
        if (Property.Possessed(self, "AI_Mode") && Property.Get(self, "AI_Mode") == 5)
            return;
        T2SetParticleGroupActive(self, true);
        T2BroadcastSchema(self, "steam");
        SetOneShotTimer("SteamOff", 1.2);
        SetOneShotTimer("SteamTimer", Data.RandInt(5, 10).tofloat());
    }

    function OnSlain()
    {
        SetData("SteamStopped", 1);
        T2SetParticleGroupActive(self, false);
    }

    function OnMessage()
    {
        if (message().message == "SteamOff")
            T2SetParticleGroupActive(self, false);
    }
}

class SummonMeBoiler extends SqRootScript
{
    function OnSim()
    {
        if (!message().starting || IsDataSet("MyBoiler"))
            return;
        if (!Object.Exists("RobotBoiler"))
            return;
        local b = Object.Create("RobotBoiler");
        Object.Teleport(b, Object.Position(self), Object.Facing(self));
        Link.Create("DetailAttachement", b, self);
        SetData("MyBoiler", b);
    }
}

class ContainWaterProp extends SqRootScript
{
    function OnBeginScript()
    {
        ActReact.SubscribeToStimulus(self, "WaterStim");
    }

    function OnEndScript()
    {
        ActReact.UnsubscribeToStimulus(self, "WaterStim");
    }

    function OnWaterStimStimulus()
    {
        local host = 0;
        local dl = Link.GetOne("DetailAttachement", self);
        if (dl != 0)
            host = LinkDest(dl);
        else
        {
            local cl = Link.GetOne("~Contains", self);
            if (cl != 0)
                host = LinkDest(cl);
        }
        if (host != 0 && Object.Exists(host))
        {
            local src = 0;
            try { src = message().source; } catch (e) {}
            Damage.Slay(host, src);
        }
    }
}

class WorkerRobot extends SqRootScript
{
    function OnAlertness()
    {
        local lvl = message().level;
        if (lvl >= 1)
        {
            if (Object.Exists("M-WorkBot-CameraOut") && !Object.HasMetaProperty(self, "M-WorkBot-CameraOut"))
                Object.AddMetaProperty(self, "M-WorkBot-CameraOut");
        }
        else
        {
            if (Object.Exists("M-WorkBot-CameraOut") && Object.HasMetaProperty(self, "M-WorkBot-CameraOut"))
                Object.RemoveMetaProperty(self, "M-WorkBot-CameraOut");
        }

        if (lvl >= 2)
        {
            if (Object.Exists("M-WorkBot-Searching") && !Object.HasMetaProperty(self, "M-WorkBot-Searching"))
                Object.AddMetaProperty(self, "M-WorkBot-Searching");
        }
        else
        {
            if (Object.Exists("M-WorkBot-Searching") && Object.HasMetaProperty(self, "M-WorkBot-Searching"))
                Object.RemoveMetaProperty(self, "M-WorkBot-Searching");
        }
    }
}

class NoticesPlayerBumps extends SqRootScript
{
    function OnBeginScript()
    {
        Physics.SubscribeMsg(self, ePhysScriptMsgType.kCollisionMsg);
    }

    function OnEndScript()
    {
        Physics.UnsubscribeMsg(self, ePhysScriptMsgType.kCollisionMsg);
    }

    function OnPhysCollision()
    {
        local coll = 0;
        try { coll = message().collObj; } catch (e) {}
        if (coll != 0 && Object.Exists(coll) && Object.InheritsFrom(coll, "Avatar"))
        {
            AI.SetMinimumAlert(self, 2);
            SetOneShotTimer("Uncap", 5.0);
        }
    }

    function OnTimer()
    {
        if (message().name == "Uncap")
            AI.SetMinimumAlert(self, 0);
    }
}

class CleanUpAttack extends SqRootScript
{
    function OnSlain()
    {
        Sound.HaltSpeech(self);
    }

    function OnMessage()
    {
        if (message().message == "AbortAttack")
            Sound.HaltSpeech(self);
    }
}

class MechCherub extends SqRootScript
{
    function OnSlain()
    {
        Sound.HaltSpeech(self);
        T2SetParticleGroupActive(self, false);
    }
}

// ============================================================================
// C. Puzzles, Traps, Locks & World Objects
// ============================================================================

class TransformLock extends SqRootScript
{
    function OnNowUnlocked()
    {
        T2TweqControl(self, eTweqType.kTweqTypeModels, eTweqDo.kTweqDoActivate);
        T2TweqControl(self, eTweqType.kTweqTypeJoints, eTweqDo.kTweqDoActivate);
        Property.Set(self, "KeyDst", "RegionMask", 0);
        Sound.PlayEnvSchema(self, "Event Acquire", self, 0, 0);
    }
}

class NumberButton extends SqRootScript
{
    function ParseTrailingDigit()
    {
        if (!Property.Possessed(self, "OTxtRepr0"))
            return 0;
        local txt = Property.Get(self, "OTxtRepr0");
        if (txt == null || txt.len() == 0)
            return 0;
        local last = txt[txt.len() - 1];
        if (last >= '0' && last <= '9')
            return last - '0';
        return 0;
    }

    function OnFrobWorldEnd()
    {
        if (Locked.IsLocked(self))
            return;

        if (Property.Possessed(self, "TrapQVar"))
        {
            local qv = Property.Get(self, "TrapQVar");
            if (qv != null && qv != "")
            {
                local digit = ParseTrailingDigit();
                local cur = Quest.Get(qv);
                if (cur == null)
                    cur = 0;
                local nextVal = (cur * 10 + digit) % 10000;
                Quest.Set(qv, nextVal);
            }
        }
    }
}

class Odometer extends SqRootScript
{
    function UpdateWheels(val)
    {
        if (val == null || val < 0)
            val = 0;
        local d1 = (val / 1000) % 10;
        local d2 = (val / 100) % 10;
        local d3 = (val / 10) % 10;
        local d4 = val % 10;
        Property.Set(self, "JointPos", "Joint 1", d1.tofloat() * 36.0);
        Property.Set(self, "JointPos", "Joint 2", d2.tofloat() * 36.0);
        Property.Set(self, "JointPos", "Joint 3", d3.tofloat() * 36.0);
        Property.Set(self, "JointPos", "Joint 4", d4.tofloat() * 36.0);
    }

    function CheckCodeRelay(val)
    {
        local matched = false;
        foreach (l in Link.GetAll("ScriptParams", self))
        {
            local relay = LinkDest(l);
            foreach (rl in Link.GetAll("ScriptParams", relay))
            {
                local trig = LinkDest(rl);
                if (Property.Possessed(trig, "TrapQVar"))
                {
                    local spec = Property.Get(trig, "TrapQVar");
                    local colon = spec.find(":");
                    if (colon != null && colon >= 2 && spec[0] == '"')
                    {
                        try {
                            local targetVal = spec.slice(1, colon).tointeger();
                            if (targetVal == val)
                                matched = true;
                        } catch (e) {}
                    }
                }
            }
        }
        T2BroadcastSchema(self, matched ? "digisuc" : "digiclk");
    }

    function OnSim()
    {
        if (!message().starting)
            return;
        if (Property.Possessed(self, "TrapQVar"))
        {
            local qv = Property.Get(self, "TrapQVar");
            if (qv != null && qv != "")
            {
                Quest.SubscribeMsg(self, qv, eQuestDataType.kQuestDataMission);
                UpdateWheels(Quest.Get(qv));
            }
        }
    }

    function OnQuestChange()
    {
        local val = message().m_newValue;
        UpdateWheels(val);
        CheckCodeRelay(val);
    }
}

class DoubleButton extends SqRootScript
{
    function SetSwitchState(turnOn, playSound)
    {
        if (turnOn)
            SetData("BtnOn", 1);
        else
            ClearData("BtnOn");

        if (Property.Possessed(self, "StTweqJoints"))
        {
            Property.Set(self, "StTweqJoints", "Joint1AnimS", turnOn ? 1 : 0);
            Property.Set(self, "StTweqJoints", "Joint2AnimS", turnOn ? 0 : 1);
        }
        T2TweqControl(self, eTweqType.kTweqTypeJoints, eTweqDo.kTweqDoActivate);

        if (playSound)
        {
            Sound.PlayEnvSchema(self, "Event StateChange", self, 0, eEnvSoundLoc.kEnvSoundAtObjLoc);
            foreach (l in Link.GetAll("SoundDescription", self))
                Sound.PlaySchema(self, LinkDest(l), self);
        }
        T2BroadcastControl(self, turnOn ? "TurnOn" : "TurnOff");
    }

    function OnFrobWorldEnd()
    {
        if (Locked.IsLocked(self))
            return;
        SetSwitchState(!IsDataSet("BtnOn"), true);
    }

    function OnTurnOn()
    {
        if (!IsDataSet("BtnOn"))
            SetSwitchState(true, false);
    }

    function OnTurnOff()
    {
        if (IsDataSet("BtnOn"))
            SetSwitchState(false, false);
    }

    function OnMessage()
    {
        if (message().message == "Toggle")
            SetSwitchState(!IsDataSet("BtnOn"), true);
    }
}

class GasLight extends SqRootScript
{
    function SetGasFrobState(lit)
    {
        if (lit)
        {
            if (Object.Exists("FrobInert") && Object.HasMetaProperty(self, "FrobInert"))
                Object.RemoveMetaProperty(self, "FrobInert");
            if (Property.Possessed(self, "SuspObj"))
                Property.Set(self, "SuspObj", "Is Suspicious", false);
        }
        else
        {
            if (Object.Exists("FrobInert") && !Object.HasMetaProperty(self, "FrobInert"))
                Object.AddMetaProperty(self, "FrobInert");
            if (Property.Possessed(self, "SuspObj"))
                Property.Set(self, "SuspObj", "Is Suspicious", true);
        }
    }

    function OnSim()
    {
        if (message().starting)
        {
            local curMode = Light.GetMode(self);
            if (curMode == ANIM_LIGHT_MODE_EXTINGUISH || curMode == ANIM_LIGHT_MODE_MINIMUM)
                SetGasFrobState(false);
            else if (Object.Exists("FrobInert") && Object.HasMetaProperty(self, "FrobInert"))
                Object.RemoveMetaProperty(self, "FrobInert");
        }
    }

    function OnBeginScript()
    {
        ActReact.SubscribeToStimulus(self, "WaterStim");
        ActReact.SubscribeToStimulus(self, "FireStim");
        ActReact.SubscribeToStimulus(self, "KOGas");
    }

    function OnEndScript()
    {
        ActReact.UnsubscribeToStimulus(self, "WaterStim");
        ActReact.UnsubscribeToStimulus(self, "FireStim");
        ActReact.UnsubscribeToStimulus(self, "KOGas");
    }

    function OnTurnOn() { SetGasFrobState(true); }
    function OnTurnOff() { SetGasFrobState(false); }
    function OnWaterStimStimulus() { SetGasFrobState(false); }
    function OnKOGasStimulus() { SetGasFrobState(false); }
    function OnFireStimStimulus() { SetGasFrobState(true); }
    function OnFrobWorldEnd() { PostMessage(self, "TurnOff"); }
}

class ConveyorBelt extends SqRootScript
{
    function OnSim()
    {
        if (message().starting && Property.Possessed(self, "ConveyorVel") && !IsDataSet("OrigVel"))
            SetData("OrigVel", Property.Get(self, "ConveyorVel"));
    }

    function OnTurnOn()
    {
        local eff = T2EvalTrapState(this, true);
        if (eff == null) return;
        if (eff && IsDataSet("OrigVel"))
            Property.SetSimple(self, "ConveyorVel", GetData("OrigVel"));
        else if (!eff)
            Property.SetSimple(self, "ConveyorVel", vector(0, 0, 0));
    }

    function OnTurnOff()
    {
        local eff = T2EvalTrapState(this, false);
        if (eff == null) return;
        if (!eff)
            Property.SetSimple(self, "ConveyorVel", vector(0, 0, 0));
        else if (IsDataSet("OrigVel"))
            Property.SetSimple(self, "ConveyorVel", GetData("OrigVel"));
    }
}

class SubDoorJoints extends SqRootScript
{
    function OnDoorOpening() { T2TweqControl(self, eTweqType.kTweqTypeJoints, eTweqDo.kTweqDoForward); }
    function OnDoorClosing() { T2TweqControl(self, eTweqType.kTweqTypeJoints, eTweqDo.kTweqDoReverse); }
}

class SlayFind extends SqRootScript
{
    function OnSlain() { T2BroadcastControl(self, "TurnOn"); }
}

class FrobFind extends SqRootScript
{
    function OnFrobWorldEnd() { T2BroadcastControl(self, "TurnOn"); }
}

class TrapFindSecret extends SqRootScript
{
    function OnTurnOn()
    {
        if (IsDataSet("SecretFound"))
            return;
        SetData("SecretFound", 1);

        local cur = Quest.Get("SecretsFound");
        if (cur == null) cur = 0;
        Quest.Set("SecretsFound", cur + 1);

        local drs = Quest.Get("DrSSecrets");
        if (drs == null) drs = 0;
        Quest.Set("DrSSecrets", drs + 1);

        DarkGame.FoundObject(self);
        local player = T2FindPlayer();
        if (player != 0 && Object.Exists(player))
            PostMessage(player, "FoundSecret");
    }
}

class SecretSounds extends SqRootScript
{
    function OnMessage()
    {
        if (message().message == "FoundSecret")
        {
            Sound.PlaySchemaAmbient(self, "new_obj");
            local txt = Data.GetString("PlayHint", "FoundSecret", "", "strings");
            if (txt != "")
                DarkUI.TextMessage(txt);
        }
        else if (message().message == "StartLoGrav")
        {
            local dur = 20.0;
            try { if (message().data > 0) dur = message().data.tofloat(); } catch (e) {}
            SetOneShotTimer("EndLoGrav", dur);
        }
    }

    function OnTimer()
    {
        if (message().name == "EndLoGrav")
            Physics.SetGravity(self, 1.0);
    }
}

class TrapRevert extends SqRootScript
{
    function OnTurnOn()
    {
        local eff = T2EvalTrapState(this, true);
        if (eff == null)
            return;
        T2BroadcastControl(self, eff ? "TurnOn" : "TurnOff");
        local dur = T2GetTimingSec(self, 5.0);
        SetOneShotTimer("RevertTimer", dur, eff);
    }

    function OnTurnOff()
    {
        local eff = T2EvalTrapState(this, false);
        if (eff == null)
            return;
        T2BroadcastControl(self, eff ? "TurnOn" : "TurnOff");
    }

    function OnTimer()
    {
        if (message().name == "RevertTimer")
        {
            local wasOn = true;
            try { wasOn = message().data; } catch (e) {}
            T2BroadcastControl(self, wasOn ? "TurnOff" : "TurnOn");
        }
    }
}

class TrapNonFinalComplete extends SqRootScript
{
    function CheckGoals()
    {
        if (IsDataSet("HaveFired"))
            return;

        local diff = T2GetDifficulty();
        local anyGoal = false;
        for (local i = 0; i < 16; i++)
        {
            local st = Quest.Get("GOAL_STATE_" + i);
            if (st == null)
                continue;
            local vis = Quest.Get("GOAL_VISIBLE_" + i);
            if (vis == 0)
                continue;
            local fin = Quest.Get("GOAL_FINAL_" + i);
            if (fin == 1)
                continue;
            local opt = Quest.Get("GOAL_OPTIONAL_" + i);
            if (opt == 1)
                continue;
            local minD = Quest.Get("GOAL_MIN_DIFF_" + i);
            if (minD != null && diff < minD)
                continue;
            local maxD = Quest.Get("GOAL_MAX_DIFF_" + i);
            if (maxD != null && diff > maxD)
                continue;

            anyGoal = true;
            local rev = Quest.Get("GOAL_REVERSE_" + i);
            if (rev == 1)
            {
                if (st == 3)
                    return;
            }
            else if (st != 1)
            {
                return;
            }
        }
        if (anyGoal)
        {
            SetData("HaveFired", 1);
            T2BroadcastControl(self, "TurnOn");
        }
    }

    function OnSim()
    {
        if (!message().starting)
            return;
        for (local i = 0; i < 16; i++)
        {
            if (Quest.Get("GOAL_STATE_" + i) != null)
                Quest.SubscribeMsg(self, "GOAL_STATE_" + i, eQuestDataType.kQuestDataMission);
        }
        SetOneShotTimer("InitGoalChk", 0.5);
    }

    function OnQuestChange() { CheckGoals(); }

    function OnTimer()
    {
        if (message().name == "InitGoalChk")
            CheckGoals();
    }
}

class TrigOBBPlayer extends SqRootScript
{
    function OnBeginScript()
    {
        Physics.SubscribeMsg(self, ePhysScriptMsgType.kEnterExitMsg);
    }

    function OnEndScript()
    {
        Physics.UnsubscribeMsg(self, ePhysScriptMsgType.kEnterExitMsg);
    }

    function HandleEnterExit(isEnter)
    {
        local obj = 0;
        try { obj = message().transObj; } catch (e) {}
        if (obj == 0 || !Object.Exists(obj) || !Object.InheritsFrom(obj, "Avatar"))
            return;
        local eff = T2EvalTrapState(this, isEnter);
        if (eff == null)
            return;
        T2BroadcastControl(self, eff ? "TurnOn" : "TurnOff");
    }

    function OnPhysEnter() { HandleEnterExit(true); }
    function OnPhysExit() { HandleEnterExit(false); }
}

class TrigRoomObject extends SqRootScript
{
    function IsTargetRoom(roomObj)
    {
        foreach (l in Link.GetAll("Route", self))
        {
            if (LinkDest(l) == roomObj)
                return true;
        }
        return false;
    }

    function CheckTransit(toRoom, fromRoom)
    {
        if (IsTargetRoom(toRoom))
        {
            local eff = T2EvalTrapState(this, true);
            if (eff != null)
                T2BroadcastControl(self, eff ? "TurnOn" : "TurnOff");
        }
        else if (IsTargetRoom(fromRoom))
        {
            local eff = T2EvalTrapState(this, false);
            if (eff != null)
                T2BroadcastControl(self, eff ? "TurnOn" : "TurnOff");
        }
    }

    function OnObjRoomTransit()
    {
        CheckTransit(message().ToObjId, message().FromObjId);
    }
}

class TrigRoomDeposit extends TrigRoomObject
{
    function TryCompleteDeposit()
    {
        local player = T2FindPlayer();
        if (player != 0 && Container.IsHeld(player, self))
        {
            SetOneShotTimer("DepositDelay", 0.4);
            return;
        }
        local eff = T2EvalTrapState(this, true);
        if (eff != null)
            T2BroadcastControl(self, eff ? "TurnOn" : "TurnOff");
    }

    function OnObjRoomTransit()
    {
        local toR = message().ToObjId;
        local fromR = message().FromObjId;
        if (IsTargetRoom(toR))
        {
            SetData("InRoom", 1);
            TryCompleteDeposit();
        }
        else if (IsTargetRoom(fromR))
        {
            ClearData("InRoom");
            local eff = T2EvalTrapState(this, false);
            if (eff != null)
                T2BroadcastControl(self, eff ? "TurnOn" : "TurnOff");
        }
    }

    function OnTimer()
    {
        if (message().name == "DepositDelay" && IsDataSet("InRoom"))
            TryCompleteDeposit();
    }
}

class TrigRoomDelivery extends TrigRoomDeposit {}

class TrigRoomPopChange extends SqRootScript
{
    function Fire(isOn)
    {
        local eff = T2EvalTrapState(this, isOn);
        if (eff != null)
            T2BroadcastControl(self, eff ? "TurnOn" : "TurnOff");
    }

    function OnPlayerRoomEnter() { Fire(true); }
    function OnPlayerRoomExit() { Fire(false); }
    function OnCreatureRoomEnter() { Fire(true); }
    function OnCreatureRoomExit() { Fire(false); }
}

class TrapTexture extends SqRootScript
{
    function ApplyTex(isOn)
    {
        local eff = T2EvalTrapState(this, isOn);
        if (eff == null)
            return;
        local texOff = Property.Possessed(self, "TerrRepOff") ? Property.Get(self, "TerrRepOff") : "";
        local texOn = Property.Possessed(self, "TerrRepOn") ? Property.Get(self, "TerrRepOn") : "";
        if (texOff == "" || texOn == "")
            return;
        if (eff)
            AnimTexture.ChangeTexture(self, null, texOff, null, texOn);
        else
            AnimTexture.ChangeTexture(self, null, texOn, null, texOff);
    }

    function OnTurnOn() { ApplyTex(true); }
    function OnTurnOff() { ApplyTex(false); }
}

class WaxDoll extends SqRootScript
{
    function OnContained()
    {
        if (message().container == Object.Named("Player"))
        {
            if (message().event != 3)
                PostMessage(message().container, "gotthewax");
            else
                PostMessage(message().container, "lostthewax");
        }
    }

    function OnMessage()
    {
        if (message().message.tolower() == "heardit")
            Property.SetSimple(self, "GameName", "Name_WaxBankKey");
    }
}

class KillWax extends SqRootScript
{
    function OnContained()
    {
        if (Property.Possessed(self, "StTweqDelete"))
        {
            local flags = Property.Get(self, "StTweqDelete", "AnimS").tointeger();
            if (message().event != 3)
                Property.Set(self, "StTweqDelete", "AnimS", flags & ~1);
            else
                Property.Set(self, "StTweqDelete", "AnimS", flags | 1);
        }
    }
}

class GuidingBeacon extends SqRootScript
{
    function OnFrobWorldEnd()
    {
        local vo = Object.Named("GuidBeacVO");
        if (vo != 0 && Object.Exists(vo))
            PostMessage(vo, "TurnOn");
    }
}

class PhysARContact extends SqRootScript
{
    function OnBeginScript()
    {
        Physics.SubscribeMsg(self, ePhysScriptMsgType.kContactMsg);
    }

    function OnEndScript()
    {
        Physics.UnsubscribeMsg(self, ePhysScriptMsgType.kContactMsg);
    }

    function OnPhysContactCreate()
    {
        local obj = 0;
        try { obj = message().contactObj; } catch (e) {}
        if (obj != 0 && Object.Exists(obj))
        {
            local fire = Object.Named("FireStim");
            if (fire != 0)
                ActReact.Stimulate(obj, fire, 2.0, self);
        }
    }
}

class Clock extends SqRootScript
{
    function GetMinutes()
    {
        local baseMins = IsDataSet("BaseSetting") ? GetData("BaseSetting").tofloat() : 0.0;
        local baseTime = IsDataSet("BaseTime") ? GetData("BaseTime").tofloat() : 0.0;
        local elapsedMins = (Engine.SimTime().tofloat() - baseTime) / 60000.0;
        return baseMins + elapsedMins;
    }

    function UpdateHands()
    {
        if (!Property.Possessed(self, "JointPos"))
            return;
        local mins = GetMinutes();
        Property.Set(self, "JointPos", "Joint 1", (mins * 0.5) % 360.0);
        Property.Set(self, "JointPos", "Joint 2", (mins * 6.0) % 360.0);
    }

    function OnSim()
    {
        if (!message().starting)
            return;
        if (!IsDataSet("BaseSetting"))
        {
            local initMins = 0;
            if (Property.Possessed(self, "ScriptTiming"))
                initMins = Property.Get(self, "ScriptTiming");
            SetData("BaseSetting", initMins);
        }
        if (!IsDataSet("BaseTime"))
            SetData("BaseTime", Engine.SimTime());

        UpdateHands();
        SetOneShotTimer("Tock", 60.0);
    }

    function OnTimer()
    {
        if (message().name != "Tock")
            return;
        UpdateHands();
        SetOneShotTimer("Tock", 60.0);
    }

    function OnFrobWorldEnd()
    {
        UpdateHands();
        local frobber = 0;
        try { frobber = message().Frobber; } catch (e) {}
        Sound.PlayEnvSchema(self, "Event Activate", self, frobber, eEnvSoundLoc.kEnvSoundAtObjLoc);
    }
}

class BigClockFace extends SqRootScript
{
    function OnSim()
    {
        if (message().starting)
            SetOneShotTimer("TockTimer", 1.0);
    }

    function OnTimer()
    {
        if (message().name != "TockTimer")
            return;
        local t = Engine.SimTime();
        if (Property.Possessed(self, "JointPos"))
        {
            local sec = (t / 1000.0) % 60.0;
            local min = (t / 60000.0) % 60.0;
            Property.Set(self, "JointPos", "Joint 1", sec * 6.0);
            Property.Set(self, "JointPos", "Joint 2", min * 6.0);
        }
        SetOneShotTimer("TockTimer", 1.0);
    }
}

class Instrument extends SqRootScript
{
    function PlayInstrument(fromInv)
    {
        local aborted = false;
        try { aborted = message().Abort; } catch (e) {}
        if (aborted)
            return;

        local frobber = 0;
        try { frobber = message().Frobber; } catch (e) {}
        if (frobber == 0 || !Object.Exists(frobber))
            frobber = T2FindPlayer();

        if (fromInv)
        {
            local now = GetTime();
            if (IsDataSet("LastUse") && GetData("LastUse") == now)
                return;
            SetData("LastUse", now);

            if (Object.InheritsFrom(self, "SignalWhistle") && Object.Exists("use_birdcall"))
            {
                if (!Sound.PlaySchemaAtObject(self, "use_birdcall", frobber))
                    Sound.PlaySchemaAmbient(self, "use_birdcall");
                return;
            }
        }

        local loc = fromInv ? eEnvSoundLoc.kEnvSoundAmbient : eEnvSoundLoc.kEnvSoundAtObjLoc;
        local played = false;
        try {
            played = Sound.PlayEnvSchema(self, "Event Activate", self, frobber, loc);
        } catch (e) {}

        if (!played)
        {
            local schema = "";
            if (Object.InheritsFrom(self, "SignalWhistle"))
                schema = "use_birdcall";
            else if (Property.Possessed(self, "GameDesc"))
                schema = Property.Get(self, "GameDesc");

            if (schema != null && schema != "" && Object.Exists(schema))
            {
                if (fromInv)
                    Sound.PlaySchemaAmbient(self, schema);
                else
                    Sound.PlaySchemaAtObject(self, schema, self);
            }
        }
    }

    function OnFrobWorldEnd()
    {
        PlayInstrument(false);
    }

    function OnFrobInvEnd()
    {
        PlayInstrument(true);
    }
}

class RainSound extends SqRootScript
{
    function OnSim()
    {
        if (!message().starting)
            return;
        local rw = 1;
        try { rw = Engine.ConfigGetInt("render_weather"); } catch (e) {}
        if (rw == 0 && Property.Possessed(self, "AmbientHacked"))
            Property.Set(self, "AmbientHacked", "Flags", 1);
    }
}

class VisitDecal extends SqRootScript
{
    function OnTurnOn()
    {
        if (Property.Possessed(self, "RenderAlpha"))
            Property.SetSimple(self, "RenderAlpha", 1.0);
    }
}

// ============================================================================
// D. AI Reactions
// ============================================================================

class InstantiateSuspicious extends SqRootScript
{
    function OnSim()
    {
        if (message().starting && Property.Possessed(self, "SuspObj"))
            Property.Set(self, "SuspObj", "Is Suspicious", true);
    }
}

class SuspiciousReactions extends SqRootScript
{
    function OnSuspicious()
    {
        if (AI.GetAlertLevel(self) >= 2)
            return;
        local sus = 0;
        try { sus = message().suspiciousObj; } catch (e) {}
        if (sus != 0 && Object.Exists(sus))
        {
            AI.MakeGotoObjLoc(self, sus, 1, 2);
        }
    }
}

class ReactsNoisemakers extends SqRootScript
{
    function OnSignalAI()
    {
        local sig = "";
        try { sig = message().signal; } catch (e) {}
        if (sig.find("noisemaker") == 0)
            AI.SetMinimumAlert(self, 1);
    }
}

class SlayHaltSpeech extends SqRootScript
{
    function OnSlain() { Sound.HaltSpeech(self); }
}

class NoPingBack extends SqRootScript
{
    function OnAIModeChange()
    {
        if (message().mode == eAIMode.kAIM_Dead && Object.Exists("NoPingBack") && !Object.HasMetaProperty(self, "NoPingBack"))
            Object.AddMetaProperty(self, "NoPingBack");
    }
}

class Phantom extends SqRootScript
{
    function CancelFadeTimer()
    {
        if (IsDataSet("Timer"))
        {
            KillTimer(GetData("Timer"));
            ClearData("Timer");
        }
    }

    function OnMessage()
    {
        local msg = message().message;
        if (msg == "PhantomBegin")
        {
            if (Link.AnyExist("Route", self))
            {
                local dest = LinkDest(Link.GetOne("Route", self));
                if (dest != 0 && Object.Exists(dest))
                    Object.Teleport(self, vector(0.0, 0.0, 0.0), vector(0.0, 0.0, 0.0), dest);
            }
            else if (Property.Possessed(self, "AI_IdleOrgn"))
            {
                local loc = Property.Get(self, "AI_IdleOrgn", "Original Location");
                local fac = Property.Get(self, "AI_IdleOrgn", "Original Facing").tofloat();
                Object.Teleport(self, loc, vector(0.0, 0.0, fac));
            }

            Property.SetSimple(self, "HasRefs", true);
            Property.SetSimple(self, "RenderAlpha", 0.0);
            CancelFadeTimer();
            SetData("Timer", SetOneShotTimer("In", 0.0));
        }
        else if (msg == "PhantomEnd")
        {
            CancelFadeTimer();
            SetData("Timer", SetOneShotTimer("Out", 0.0));
        }
    }

    function OnTimer()
    {
        local nm = message().name;
        if (nm != "In" && nm != "Out")
            return;

        ClearData("Timer");
        local alpha = Property.Possessed(self, "RenderAlpha")
            ? Property.Get(self, "RenderAlpha").tofloat()
            : 0.0;
        local step = 0.05; // 0.5 alpha over 1.0s at 0.1s ticks

        if (nm == "Out")
        {
            if (alpha > 0.0)
            {
                local nextA = alpha - step;
                if (nextA < 0.0)
                    nextA = 0.0;
                Property.SetSimple(self, "RenderAlpha", nextA);
                SetData("Timer", SetOneShotTimer("Out", 0.1));
            }
            else
            {
                Property.SetSimple(self, "HasRefs", false);
            }
        }
        else if (nm == "In")
        {
            if (alpha < 0.5)
            {
                local nextA = alpha + step;
                if (nextA > 0.5)
                    nextA = 0.5;
                Property.SetSimple(self, "RenderAlpha", nextA);
                SetData("Timer", SetOneShotTimer("In", 0.1));
            }
        }
    }
}

class NonAutoDoor extends SqRootScript
{
    function PingDoubles()
    {
        Link.BroadcastOnAllLinksData(self, "SynchUp", "ScriptParams", "Double");
        Link.BroadcastOnAllLinksData(self, "SynchUp", "~ScriptParams", "Double");
    }

    function OnSim()
    {
        if (message().starting)
            SetData("Sim", 1);
    }

    function OnFrobWorldEnd()
    {
        if (!Locked.IsLocked(self))
        {
            Door.ToggleDoor(self);
            PingDoubles();
        }
    }

    function OnTurnOn()
    {
        if (!Locked.IsLocked(self))
        {
            Door.OpenDoor(self);
            PingDoubles();
        }
    }

    function OnOpen()
    {
        if (!Locked.IsLocked(self))
        {
            Door.OpenDoor(self);
            PingDoubles();
        }
    }

    function OnTurnOff()
    {
        Door.CloseDoor(self);
        PingDoubles();
    }

    function OnClose()
    {
        Door.CloseDoor(self);
        PingDoubles();
    }

    function OnNowLocked()
    {
        if (IsDataSet("Sim"))
            PingDoubles();
    }

    function OnNowUnlocked()
    {
        if (IsDataSet("Sim"))
            PingDoubles();
    }

    function OnSynchUp()
    {
        local partner = message().from;
        if (partner == 0 || !Object.Exists(partner))
            return;
        local pState = Door.GetDoorState(partner);
        local myState = Door.GetDoorState(self);
        if ((pState == 1 || pState == 3) && (myState == 0 || myState == 2 || myState == 4))
        {
            if (!Locked.IsLocked(self))
                Door.OpenDoor(self);
        }
        else if ((pState == 0 || pState == 2) && (myState == 1 || myState == 3 || myState == 4))
        {
            Door.CloseDoor(self);
        }
    }
}

// ============================================================================
// E. Thief II TrapFlags-Aware StdTrap Replacements
// ============================================================================

function T2ParseBase10Int(s)
{
    local t = strip(s);
    if (t.len() == 0)
        return 0;
    local neg = false;
    if (t[0] == '-')
    {
        neg = true;
        t = t.slice(1);
    }
    else if (t[0] == '+')
    {
        t = t.slice(1);
    }
    local idx = 0;
    while (idx < t.len() && t[idx] == '0')
        idx++;
    local val = (idx < t.len()) ? t.slice(idx).tointeger() : 0;
    return neg ? -val : val;
}

class Lugged extends SqRootScript
{
    function OnContained()
    {
        local c = message().container;
        if (c == 0 || !Object.InheritsFrom(c, "Avatar"))
            return;
        local ev = message().event;
        if (ev == 2)
        {
            Sound.PlaySchemaAmbient(self, "garlift");
            DrkInv.AddSpeedControl("CorpseCarry", 0.6, 0.9);
        }
        else if (ev == 3)
        {
            Sound.PlaySchemaAmbient(self, "gardrop");
            DrkInv.RemoveSpeedControl("CorpseCarry");
        }
    }
}

class LastMissionLoot extends SqRootScript
{
    function OnSim()
    {
        if (!message().starting)
            return;
        local tl = Quest.Get("total_loot");
        if (tl == null || tl == 0)
        {
            Object.Destroy(self);
        }
        else
        {
            Property.Set(self, "Loot", "Gold", tl);
            Property.Set(self, "Loot", "Gems", 0);
            Property.Set(self, "Loot", "Art", 0);
        }
    }
}

class T2StdTrap extends SqRootScript
{
    function HandleTrapMsg(isOn)
    {
        if (message().from == self)
            return;
        if (Locked.IsLocked(self))
            return;

        local flags = Property.Possessed(self, "TrapFlags") ? Property.Get(self, "TrapFlags").tointeger() : 0;
        if (isOn && (flags & 4) != 0)
            return;
        if (!isOn && (flags & 8) != 0)
            return;

        local eff = ((flags & 2) != 0) ? !isOn : isOn;
        Trigger(eff);

        if ((flags & 1) != 0)
            Property.SetSimple(self, "Locked", true);
    }

    function OnTurnOn() { HandleTrapMsg(true); }
    function OnTurnOff() { HandleTrapMsg(false); }
    function Trigger(isOn) {}
}

class T2TrapRelay extends T2StdTrap
{
    function Trigger(isOn)
    {
        if (Property.Possessed(self, "ScriptTiming"))
        {
            local pct = Property.Get(self, "ScriptTiming").tointeger();
            if (pct <= 0 || (pct < 100 && Data.RandInt(1, 100) > pct))
                return;
        }
        Link.BroadcastOnAllLinks(self, isOn ? "TurnOn" : "TurnOff", "ControlDevice");
    }
}

class T2TrapConverse extends T2StdTrap
{
    function Trigger(isOn)
    {
        if (isOn)
            AI.StartConversation(self);
    }
}

class T2TrapPatrol extends T2StdTrap
{
    function Trigger(isOn)
    {
        foreach (lnk in Link.GetAll("ControlDevice", self))
        {
            local dst = LinkDest(lnk);
            if (dst != 0 && Object.Exists(dst))
                Property.SetSimple(dst, "AI_Patrol", isOn ? 1 : 0);
        }
    }
}

class T2TrapRelease extends T2StdTrap
{
    function MoveLinks(fromFlav, toFlav)
    {
        local dests = [];
        foreach (lnk in Link.GetAll(fromFlav, self))
            dests.append(LinkDest(lnk));

        foreach (dst in dests)
        {
            Link.DestroyMany(fromFlav, self, dst);
            if (dst != 0 && Object.Exists(dst) && !Link.AnyExist(toFlav, self, dst))
                Link.Create(toFlav, self, dst);
        }
    }

    function Trigger(isOn)
    {
        if (isOn)
            MoveLinks("Contains", "Owns");
        else
            MoveLinks("Owns", "Contains");
    }
}

class T2TrapTeleporter extends T2StdTrap
{
    function Trigger(isOn)
    {
        if (!isOn)
            return;
        if (!Link.AnyExist("ControlDevice", self))
            return;
        local target = LinkDest(Link.GetOne("ControlDevice", self));
        if (target == 0)
            return;
        if (Object.InheritsFrom(target, "PlayerFactory"))
            target = Object.Named("Player");
        if (target != 0 && Object.Exists(target))
        {
            Object.Teleport(target, Object.Position(self), Object.Facing(self));
            Link.DestroyMany("AICurrentPatrol", target, 0);
        }
    }
}

class T2TrapSetQVar extends T2StdTrap
{
    function Trigger(isOn)
    {
        if (!Property.Possessed(self, "TrapQVar"))
            return;
        local expr = Property.Get(self, "TrapQVar");
        if (expr == null || expr == "")
            return;
        local colon = expr.find(":");
        if (colon == null || colon == 0 || colon + 1 >= expr.len())
            return;

        local op = expr[0];
        local arg = T2ParseBase10Int(expr.slice(1, colon));
        local qvar = strip(expr.slice(colon + 1));
        if (qvar == "")
            return;

        local cur = Quest.Get(qvar);
        local rev = !isOn;
        local val = cur;

        if (op == '=')
            val = rev ? 0 : arg;
        else if (op == '!' || op == '|')
            val = rev ? (cur & (~arg)) : (cur | arg);
        else if (op == '+')
            val = rev ? (cur - arg) : (cur + arg);
        else if (op == '-')
            val = rev ? (cur + arg) : (cur - arg);
        else if (op == '*')
            val = rev ? (arg != 0 ? cur / arg : cur) : (cur * arg);
        else if (op == '/')
            val = rev ? (cur * arg) : (arg != 0 ? cur / arg : cur);
        else if (op == '%')
            val = (!rev && arg != 0) ? (cur % arg) : cur;
        else if (op == '"')
            val = rev ? (cur / 10) : ((cur * 10 + (arg % 10)) % 100000000);
        else if (op == '{')
            val = rev ? (cur >> arg) : (cur << arg);
        else if (op == '}')
            val = rev ? (cur << arg) : (cur >> arg);
        else if (op == 'd')
        {
            local r = (arg > 0) ? Data.RandInt(1, arg) : 1;
            val = rev ? (cur - r) : (cur + r);
        }

        Quest.Set(qvar, val, 0);
    }
}

class T2TrapRequireAll extends T2StdTrap
{
    function HandleTrapMsg(isOn)
    {
        local sender = message().from;
        if (sender == self || sender == 0)
            return;
        if (Locked.IsLocked(self))
            return;

        local flags = Property.Possessed(self, "TrapFlags") ? Property.Get(self, "TrapFlags").tointeger() : 0;
        if (isOn && (flags & 4) != 0)
            return;
        if (!isOn && (flags & 8) != 0)
            return;

        SetData("Req_" + sender, isOn ? 1 : 0);

        local allOn = true;
        local count = 0;
        foreach (lnk in Link.GetAll("~ControlDevice", self))
        {
            count++;
            local src = LinkDest(lnk);
            local k = "Req_" + src;
            if (!IsDataSet(k) || GetData(k).tointeger() == 0)
            {
                allOn = false;
                break;
            }
        }
        if (count == 0)
            allOn = false;

        local prev = IsDataSet("ReqState") ? (GetData("ReqState").tointeger() != 0) : false;
        if (allOn == prev)
            return;

        SetData("ReqState", allOn ? 1 : 0);
        local eff = ((flags & 2) != 0) ? !allOn : allOn;
        Link.BroadcastOnAllLinks(self, eff ? "TurnOn" : "TurnOff", "ControlDevice");

        if ((flags & 1) != 0)
            Property.SetSimple(self, "Locked", true);
    }
}

class T2TrigFlicker extends T2StdTrap
{
    function Trigger(isOn)
    {
        if (isOn)
        {
            ActReact.React("tweq_control", 1.0, self, 0, eTweqType.kTweqTypeFlicker, eTweqDo.kTweqDoActivate);
            SetData("IsOn", 1);
        }
        else
        {
            ActReact.React("tweq_control", 1.0, self, 0, eTweqType.kTweqTypeFlicker, eTweqDo.kTweqDoHalt);
            SetData("IsOn", 0);
        }
    }

    function OnTweqComplete()
    {
        local t = 0;
        try { t = message().Type; } catch (e) {}
        if (t != eTweqType.kTweqTypeFlicker)
            return;
        if (IsDataSet("IsOn") && GetData("IsOn").tointeger() != 0)
            Link.BroadcastOnAllLinks(self, "TurnOn", "ControlDevice");
    }
}

class T2TrigQVar extends SqRootScript
{
    function ParseAndEval()
    {
        if (!Property.Possessed(self, "TrapQVar"))
            return null;
        local expr = Property.Get(self, "TrapQVar");
        if (expr == null || expr == "")
            return null;
        local colon = expr.find(":");
        if (colon == null || colon == 0 || colon + 1 >= expr.len())
            return null;

        local op = expr[0];
        local rhs = T2ParseBase10Int(expr.slice(1, colon));
        local qvar = strip(expr.slice(colon + 1));
        if (qvar == "")
            return null;

        local lhs = Quest.Get(qvar);
        local cond = false;
        if (op == '=') cond = (lhs == rhs);
        else if (op == '!' || op == '&') cond = ((lhs & rhs) != 0);
        else if (op == '>') cond = (lhs > rhs);
        else if (op == '<') cond = (lhs < rhs);
        else if (op == '"')
        {
            local sL = lhs.tostring();
            local sR = rhs.tostring();
            cond = (sL.find(sR) != null);
        }
        return [qvar, cond];
    }

    function FireIfNeeded(cond)
    {
        if (Locked.IsLocked(self))
            return;
        local flags = Property.Possessed(self, "TrapFlags") ? Property.Get(self, "TrapFlags").tointeger() : 0;
        if (cond && (flags & 4) != 0)
            return;
        if (!cond && (flags & 8) != 0)
            return;

        local eff = ((flags & 2) != 0) ? !cond : cond;
        Link.BroadcastOnAllLinks(self, eff ? "TurnOn" : "TurnOff", "ControlDevice");
        if ((flags & 1) != 0)
            Property.SetSimple(self, "Locked", true);
    }

    function OnSim()
    {
        if (!message().starting)
            return;
        local res = ParseAndEval();
        if (res == null)
            return;
        Quest.SubscribeMsg(self, res[0], 2);
        SetData("TrigPrev", res[1] ? 1 : 0);
        if (res[1])
            FireIfNeeded(true);
    }

    function OnQuestChange()
    {
        local res = ParseAndEval();
        if (res == null)
            return;
        local qname = "";
        try { qname = message().m_pName; } catch (e) {}
        if (qname != "" && qname.tolower() != res[0].tolower())
            return;
        local prev = IsDataSet("TrigPrev") ? (GetData("TrigPrev").tointeger() != 0) : false;
        if (res[1] == prev)
            return;
        SetData("TrigPrev", res[1] ? 1 : 0);
        FireIfNeeded(res[1]);
    }
}
