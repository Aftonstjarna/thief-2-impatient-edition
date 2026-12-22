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
    else if (tweqType == eTweqType.kTweqTypeRotate && Property.Possessed(oid, "StTweqRotate"))
    {
        local v = (doOp == eTweqDo.kTweqDoHalt) ? 0 : ((doOp == eTweqDo.kTweqDoReverse) ? 3 : 1);
        Property.Set(oid, "StTweqRotate", "AnimS", v);
        local axis = 1;
        if (Property.Possessed(oid, "CfgTweqRotate"))
        {
            local p = Property.Get(oid, "CfgTweqRotate", "Primary Axis");
            if (p != null && p >= 1 && p <= 3)
                axis = p;
        }
        Property.Set(oid, "StTweqRotate", "Axis " + axis + "AnimS", v);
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

class T2StdTrap extends SqRootScript
{
    function ApplyTrapInput(isOn)
    {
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

    function HandleTrapMsg(isOn)
    {
        if (message().from == self)
            return;
        ApplyTrapInput(isOn);
    }

    function OnTurnOn() { HandleTrapMsg(true); }
    function OnTurnOff() { HandleTrapMsg(false); }

    function OnTimer()
    {
        local nm = message().name;
        if (nm == "TurnOn" || nm == "TurnOff")
            ApplyTrapInput(nm == "TurnOn");
    }

    function Trigger(isOn) {}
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
        Physics.SubscribeMsg(self, 8); // PhysFellAsleep
        ScheduleSettleCheck();
    }

    function OnEndScript()
    {
        Physics.UnsubscribeMsg(self, 8);
        ReturnCam();
    }

    function OnFrobInvEnd()
    {
        local aborted = false;
        try { aborted = message().Abort; } catch (e) {}
        if (!aborted && message().Frobber == T2FindPlayer())
            ScheduleSettleCheck();
    }

    function OnContained()
    {
        if (message().event == eContainsEvent.kContainAdd || message().event == eContainsEvent.kContainCombine)
        {
            if (IsDataSet("SettleCheck"))
            {
                KillTimer(GetData("SettleCheck"));
                ClearData("SettleCheck");
            }
            ReturnCam();
        }
    }

    function OnPhysFellAsleep()
    {
        local player = T2FindPlayer();
        local throwLink = FindThrow(player);
        if (throwLink)
            StartViewing(player, throwLink);
    }

    function OnTimer()
    {
        if (message().name != "CheckOrbVelocity")
            return;
        ClearData("SettleCheck");

        local player = T2FindPlayer();
        local throwLink = FindThrow(player);
        if (!throwLink || !Physics.HasPhysics(self))
            return;

        local vel = vector();
        Physics.GetVelocity(self, vel);
        if (vel.Dot(vel) < 4.0)
            StartViewing(player, throwLink);
        else
            ScheduleSettleCheck();
    }

    function FindThrow(player)
    {
        if (!player || Link.AnyExist("~Contains", self))
            return 0;
        return Link.GetOne("CulpableFor", player, self);
    }

    function ScheduleSettleCheck()
    {
        if (!IsDataSet("SettleCheck"))
            SetData("SettleCheck", SetOneShotTimer("CheckOrbVelocity", 1.0));
    }

    function StartViewing(player, throwLink)
    {
        Camera.DynamicAttach(self);
        if (Camera.GetCameraParent() != self)
            return;

        Link.Destroy(throwLink);
        DrkPowerups.TriggerWorldFlash(player);
        T2BroadcastSchema(self, "camera_on");
    }

    function ReturnCam()
    {
        if (Camera.IsRemote() && Camera.GetCameraParent() == self)
            Camera.CameraReturn(self);
    }

    function OnFrobWorldEnd() { ReturnCam(); }
    function OnSlain() { ReturnCam(); }
    function OnDestroy() { ReturnCam(); }
}

class CamReturn extends SqRootScript
{
    function OnDamage()
    {
        if (message().damage <= 0 || self != T2FindPlayer() || !Camera.IsRemote())
            return;
        local orb = Camera.GetCameraParent();
        if (orb != 0 && Object.InheritsFrom(orb, "CameraGrenade"))
            Camera.CameraReturn(orb);
    }

    function OnSlain()
    {
        if (self == T2FindPlayer() && Camera.IsRemote())
            Camera.ForceCameraReturn();
    }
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

        local dur = T2GetTimingSec(self, 10.0);
        PostMessage(player, "StartInvis", dur);
        T2ConsumeStack(self);
    }
}

class Invisible extends SqRootScript
{
    function ApplyInvis(durSec)
    {
        if (durSec <= 0.0)
            durSec = 10.0;

        local now = Engine.SimTime();
        local durMs = (durSec * 1000.0).tointeger();

        if (Property.Possessed(self, "AI_Visibility"))
        {
            Property.Set(self, "AI_Visibility", "Last update time", now + durMs);
            Property.Set(self, "AI_Visibility", "Level", 0);
            Property.Set(self, "AI_Visibility", "Light rating", 0);
            Property.Set(self, "AI_Visibility", "Movement rating", 0);
            Property.Set(self, "AI_Visibility", "Exposure rating", 0);
        }

        Link.DestroyMany("~AIAttack", self, 0);
        Property.SetSimple(self, "INVISIBLE", -1);

        if (IsDataSet("InvisTimer"))
        {
            try { KillTimer(GetData("InvisTimer")); } catch (e) {}
            ClearData("InvisTimer");
        }
        SetData("InvisTimer", SetOneShotTimer("EndPotion", durSec));
        SetData("InvisActive", 1);
    }

    function RestoreVis()
    {
        if (IsDataSet("InvisTimer"))
        {
            try { KillTimer(GetData("InvisTimer")); } catch (e) {}
            ClearData("InvisTimer");
        }
        Property.SetSimple(self, "INVISIBLE", 0);
        if (Property.Possessed(self, "AI_Visibility"))
            Property.Set(self, "AI_Visibility", "Last update time", Engine.SimTime());
        ClearData("InvisActive");
    }

    function EndInvis()
    {
        RestoreVis();
        if (Object.Exists("M-Invisible") && Object.HasMetaProperty(self, "M-Invisible"))
            Object.RemoveMetaProperty(self, "M-Invisible");
    }

    function OnBeginScript()
    {
        if (!IsDataSet("InvisActive"))
            ApplyInvis(10.0);
    }

    function OnEndScript()
    {
        if (IsDataSet("InvisActive"))
            RestoreVis();
    }

    function OnMessage()
    {
        local msgName = message().message;
        if (msgName == "StartInvis" || msgName == "Invisible")
        {
            local dur = 10.0;
            try { if (message().data > 0) dur = message().data.tofloat(); } catch (e) {}
            ApplyInvis(dur);
        }
        else if (msgName == "Visible")
        {
            EndInvis();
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
        if (!message().starting || IsDataSet("InitialDoorOpen"))
            return;

        local state = Door.GetDoorState(self);
        switch (state)
        {
            case eDoorStatus.kDoorOpen:
            case eDoorStatus.kDoorOpening:
                SetData("InitialDoorOpen", 1);
                break;
            case eDoorStatus.kDoorClosed:
            case eDoorStatus.kDoorClosing:
                SetData("InitialDoorOpen", 0);
                break;
        }
    }

    function OnDoorOpen() { UpdateSuspicion(true); }
    function OnDoorClose() { UpdateSuspicion(false); }

    function UpdateSuspicion(open)
    {
        if (!Property.Possessed(self, "SuspObj"))
            return;
        if (!IsDataSet("InitialDoorOpen"))
            SetData("InitialDoorOpen", open ? 1 : 0);
        Property.Set(self, "SuspObj", "Is Suspicious", (open ? 1 : 0) != GetData("InitialDoorOpen"));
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
    function OnAIModeChange()
    {
        if (message().mode == eAIMode.kAIM_Dead && Property.Possessed(self, "HitPoints") && Property.Get(self, "HitPoints") > 0)
            Damage.Slay(self, 0);
    }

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
    function StopSearch()
    {
        if (IsDataSet("SearchTimer"))
        {
            KillTimer(GetData("SearchTimer"));
            ClearData("SearchTimer");
        }
        local mp = Object.Named("M-WorkBot-Searching");
        while (mp != 0 && Object.HasMetaProperty(self, mp))
            Object.RemoveMetaProperty(self, mp);
    }

    function PullCameraOut()
    {
        local mp = Object.Named("M-WorkBot-CameraOut");
        if (mp != 0 && !Object.HasMetaProperty(self, mp))
            Object.AddMetaProperty(self, mp);
    }

    function PutCameraAway()
    {
        local mp = Object.Named("M-WorkBot-CameraOut");
        while (mp != 0 && Object.HasMetaProperty(self, mp))
            Object.RemoveMetaProperty(self, mp);
    }

    function OnAlertness()
    {
        local level = message().level;
        local oldLevel = message().oldLevel;
        if (level == eAIScriptAlertLevel.kHighAlert)
        {
            StopSearch();
            PullCameraOut();
        }
        else if (level <= eAIScriptAlertLevel.kLowAlert && oldLevel > eAIScriptAlertLevel.kLowAlert)
        {
            PutCameraAway();
        }
    }

    function OnDoSearch()
    {
        if (IsDataSet("SearchTimer"))
            KillTimer(GetData("SearchTimer"));
        local mp = Object.Named("M-WorkBot-Searching");
        if (mp != 0 && !Object.HasMetaProperty(self, mp))
            Object.AddMetaProperty(self, mp);
        AI.Signal(self, "TurnAround");
        SetData("SearchTimer", SetOneShotTimer("DoneSearching", 17.0));
    }

    function OnDoneATurnAround()
    {
        local mp = Object.Named("M-WorkBot-Searching");
        if (mp != 0 && Object.HasMetaProperty(self, mp))
            AI.Signal(self, "TurnAround");
    }

    function OnDoISearch_()
    {
        local searching = Object.Named("M-WorkBot-Searching");
        local camOut = Object.Named("M-WorkBot-CameraOut");
        local busy = (searching != 0 && Object.HasMetaProperty(self, searching)) ||
            (camOut != 0 && Object.HasMetaProperty(self, camOut));
        Reply(busy ? 0 : 1);
    }

    function OnTimer()
    {
        if (message().name == "DoneSearching")
        {
            ClearData("SearchTimer");
            StopSearch();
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
        local player = T2FindPlayer();
        if (!player || coll != player)
            return;

        local level = Property.Possessed(self, "AI_Alertness")
            ? Property.Get(self, "AI_Alertness", "Level")
            : AI.GetAlertLevel(self);
        if (level < eAIScriptAlertLevel.kModerateAlert)
        {
            Property.Set(self, "AI_AlertCap", "Min level", eAIScriptAlertLevel.kModerateAlert);
            SetOneShotTimer("Uncap", 1.0);
        }
    }

    function OnTimer()
    {
        local name = message().name;
        if (name == "Uncap" || name == "RestoreBumpAlert")
        {
            if (Property.Possessed(self, "AI_AlertCap"))
                Property.Remove(self, "AI_AlertCap");
        }
    }
}

class CleanUpAttack extends SqRootScript
{
    function OnAIModeChange()
    {
        if (message().mode == eAIMode.kAIM_Dead)
            SendMessage(self, "AbortAttack");
    }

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
    function OnFrobWorldEnd()
    {
        local aborted = false;
        try { aborted = message().Abort; } catch (e) {}
        if (!aborted)
            EnterDigit();
    }

    function OnPhysCollision()
    {
        local other = 0;
        local submod = 0;
        try { other = message().collObj; submod = message().Submod; } catch (e) {}
        if (submod == 4 && other && !Object.InheritsFrom(other, "Creature") &&
            !Object.InheritsFrom(other, "Avatar"))
            EnterDigit();
    }

    function EnterDigit()
    {
        if (!Property.Possessed(self, "TrapQVar") || Locked.IsLocked(self))
            return;
        local name = Property.Get(self, "TrapQVar");
        local texture = Property.Possessed(self, "OTxtRepr0") ? Property.Get(self, "OTxtRepr0") : "";
        if (typeof name != "string" || !name.len() || typeof texture != "string")
            return;

        local digit = null;
        foreach (character in texture)
        {
            if (character == '/' || character == '\\')
                digit = null;
            else if (digit == null && character >= '0' && character <= '9')
                digit = character - '0';
        }
        if (digit != null)
            Quest.Set(name, (Quest.Get(name) % 10000000) * 10 + digit);
    }
}

class Odometer extends SqRootScript
{
    function OnBeginScript()
    {
        local name = Property.Possessed(self, "TrapQVar") ? Property.Get(self, "TrapQVar") : "";
        if (typeof name == "string" && name.len())
            Quest.SubscribeMsg(self, name);
    }

    function OnEndScript()
    {
        local name = Property.Possessed(self, "TrapQVar") ? Property.Get(self, "TrapQVar") : "";
        if (typeof name == "string" && name.len())
            Quest.UnsubscribeMsg(self, name);
    }

    function OnSim()
    {
        if (message().starting && !IsDataSet("Moving"))
            Advance(false);
    }

    function OnQuestChange()
    {
        if (!IsDataSet("Moving"))
            Advance(false);
    }

    function OnTweqComplete()
    {
        local t = 0;
        try { t = message().Type; } catch (e) {}
        if (t == eTweqType.kTweqTypeJoints && IsDataSet("Moving"))
        {
            ClearData("Moving");
            Advance(true);
        }
    }

    function Advance(playClick)
    {
        if (!Property.Possessed(self, "JointPos") || !Property.Possessed(self, "CfgTweqJoints"))
            return;
        local name = Property.Get(self, "TrapQVar");
        if (typeof name != "string" || !name.len())
            return;

        local display = Quest.Get(name) % 10000;
        local digits = display;
        local primary = 0;
        local reverse = false;
        for (local joint = 1; joint <= 4; ++joint)
        {
            local position = Property.Get(self, "JointPos", "Joint " + joint);
            local target = (digits % 10) * 36;
            digits /= 10;
            local difference = (position.tointeger() + 360 - target) % 360;
            if (difference > 180)
                difference = 360 - difference;

            local field = "    rate-low-high" + (joint > 1 ? joint.tostring() : "");
            local limits = Property.Get(self, "CfgTweqJoints", field);
            if (!primary && difference > 8)
            {
                primary = joint;
                reverse = position > target;
                Property.Set(self, "CfgTweqJoints", "Primary Joint", joint);
                Property.Set(self, "CfgTweqJoints", field,
                    vector(limits.x, reverse ? target : position, reverse ? position : target));
            }
            else
                Property.Set(self, "CfgTweqJoints", field, vector(limits.x, position, position));
        }

        if (playClick)
        {
            local accepted = !primary && IsAcceptedCode(name, display);
            local schema = Object.Named(accepted ? "digisuc" : "digiclk");
            if (schema)
                Sound.PlaySchemaAtObject(self, schema, self);
        }
        if (primary)
        {
            SetData("Moving", true);
            T2TweqControl(self, eTweqType.kTweqTypeJoints,
                reverse ? eTweqDo.kTweqDoReverse : eTweqDo.kTweqDoForward);
        }
    }

    function IsAcceptedCode(name, display)
    {
        foreach (link in Link.GetAll("ScriptParams", self))
        {
            if (LinkTools.LinkGetData(link, "") != "CodeRelay")
                continue;
            foreach (route in Link.GetAll("ScriptParams", LinkDest(link)))
            {
                if (LinkTools.LinkGetData(route, "") != "CodeRelay")
                    continue;
                local target = LinkDest(route);
                if (!Property.Possessed(target, "TrapQVar"))
                    continue;
                local spec = Property.Get(target, "TrapQVar");
                if (typeof spec != "string" || spec.len() < 4)
                    continue;
                local colon = spec.find(":");
                if (colon == null || colon < 2 || colon >= spec.len() - 1 || spec[0] != '"')
                    continue;
                if (spec.slice(colon + 1) != name)
                    continue;
                local val = T2ParseBase10Int(spec.slice(1, colon));
                local mod = 1;
                for (local i = 1; i < colon; ++i)
                    mod *= 10;
                if (mod == 10000 && val == display)
                    return true;
            }
        }
        return false;
    }
}

class T2RotateLever extends SqRootScript
{
    function OnFrobWorldEnd()
    {
        local aborted = false;
        try { aborted = message().Abort; } catch (e) {}
        if (!aborted && !Locked.IsLocked(self))
            Move(!TargetIsOn());
    }

    function OnTurnOn() { Move(true); }
    function OnTurnOff() { Move(false); }
    function OnGoForward() { Move(true); }
    function OnGoBackward() { Move(false); }
    function OnToggle() { Move(!TargetIsOn()); }
    function OnToggleNoSE() { Move(!TargetIsOn()); }
    function OnTarget_() { Reply(TargetIsOn()); }

    function StateIsOn(oid, prop)
    {
        local animS = Property.Get(oid, prop, "AnimS").tointeger();
        return ((animS & 1) != 0) ? ((animS & 2) == 0) : ((animS & 2) != 0);
    }

    function OnSynchUp()
    {
        local source = message().from;
        local stateProperty = Property.Possessed(source, "StTweqJoints") ? "StTweqJoints" : "StTweqRotate";
        if (Property.Possessed(source, stateProperty))
            Move(StateIsOn(source, stateProperty));
    }

    function TargetIsOn()
    {
        if (IsDataSet("TargetOn"))
            return GetData("TargetOn");
        return Property.Possessed(self, "StTweqRotate") && StateIsOn(self, "StTweqRotate");
    }

    function Move(turnOn)
    {
        if (turnOn == TargetIsOn())
            return;
        SetData("TargetOn", turnOn);
        T2TweqControl(self, eTweqType.kTweqTypeRotate,
            turnOn ? eTweqDo.kTweqDoForward : eTweqDo.kTweqDoReverse);
        Sound.PlayEnvSchema(self, turnOn ? "Event StateChange, DirectionState Forward" :
            "Event StateChange, DirectionState Reverse", self, 0, eEnvSoundLoc.kEnvSoundAtObjLoc);
        foreach (link in Link.GetAll("~FrobProxy", self))
        {
            local dst = LinkDest(link);
            if (!Object.Exists(dst))
                continue;
            if (Property.Possessed(dst, "StTweqRotate"))
                PostMessage(dst, "SynchUp");
            else
                PostMessage(dst, turnOn ? "GoForward" : "GoBackward");
        }
    }

    function OnTweqComplete()
    {
        local t = 0;
        try { t = message().Type; } catch (e) {}
        if (t != eTweqType.kTweqTypeRotate || !IsDataSet("TargetOn"))
            return;
        local turnOn = TargetIsOn();
        Link.BroadcastOnAllLinks(self, turnOn ? "TurnOn" : "TurnOff", "ControlDevice");
    }
}

class DoubleButton extends SqRootScript
{
    function OnBeginScript() { Physics.SubscribeMsg(self, ePhysScriptMsgType.kCollisionMsg); }
    function OnEndScript() { Physics.UnsubscribeMsg(self, ePhysScriptMsgType.kCollisionMsg); }

    function OnFrobWorldEnd()
    {
        local aborted = false;
        try { aborted = message().Abort; } catch (e) {}
        if (!aborted)
            Toggle();
    }

    function OnPhysCollision()
    {
        local other = 0;
        local submod = 0;
        try { other = message().collObj; submod = message().Submod; } catch (e) {}
        if (submod == 4 && other && !Object.InheritsFrom(other, "Creature") &&
            !Object.InheritsFrom(other, "Avatar"))
            Toggle();
    }

    function OnTurnOn() { Move(true); }
    function OnTurnOff() { Move(false); }
    function OnGoForward() { Move(true); }
    function OnGoBackward() { Move(false); }
    function OnToggle() { Toggle(); }
    function OnToggleNoSE() { Toggle(false); }
    function OnTarget_() { Reply(IsForward()); }

    function OnSynchUp()
    {
        local source = message().from;
        local stateProperty = Property.Possessed(source, "StTweqJoints") ? "StTweqJoints" : "StTweqRotate";
        if (Property.Possessed(source, stateProperty))
        {
            local animS = Property.Get(source, stateProperty, "AnimS").tointeger();
            local forward = ((animS & 1) != 0) ? ((animS & 2) == 0) : ((animS & 2) != 0);
            Move(forward, false);
        }
    }

    function IsForward()
    {
        if (!Property.Possessed(self, "StTweqJoints"))
            return false;
        local animS = Property.Get(self, "StTweqJoints", "AnimS").tointeger();
        // When active (bit 0), Reverse=0 means moving forward.
        // When halted (bit 0 clear), Reverse=2 means resting at the forward limit (next move is reverse).
        return ((animS & 1) != 0) ? ((animS & 2) == 0) : ((animS & 2) != 0);
    }

    function Toggle(sideEffects = true)
    {
        Move(!IsForward(), sideEffects);
    }

    function Move(forward, sideEffects = true)
    {
        if (Locked.IsLocked(self))
        {
            NotifyParameter("ErrorOutput", "TurnOn");
            return;
        }
        if (forward == IsForward())
            return;

        SetData("PendingOutput", forward ? 1 : 0);
        T2TweqControl(self, eTweqType.kTweqTypeJoints,
            forward ? eTweqDo.kTweqDoForward : eTweqDo.kTweqDoReverse);
        SetJointDirection("Joint1AnimS", !forward);
        SetJointDirection("Joint2AnimS", forward);
        Sound.PlayEnvSchema(self, forward ? "Event StateChange, DirectionState Forward" :
            "Event StateChange, DirectionState Reverse", self, 0, eEnvSoundLoc.kEnvSoundAtObjLoc);
        Link.BroadcastOnAllLinks(self, "SynchUp", "~FrobProxy");
        if (sideEffects)
            NotifyParameter("SideEffect", "ToggleNoSE");
    }

    function SetJointDirection(field, forward)
    {
        if (!Property.Possessed(self, "StTweqJoints"))
            return;
        local flags = Property.Get(self, "StTweqJoints", field);
        Property.Set(self, "StTweqJoints", field, (flags & ~2) | (forward ? 1 : 3));
    }

    function NotifyParameter(label, event)
    {
        foreach (link in Link.GetAll("ScriptParams", self))
        {
            if (LinkTools.LinkGetData(link, "") == label)
                PostMessage(LinkDest(link), event);
        }
    }

    function OnTweqComplete()
    {
        local t = 0;
        local dir = 0;
        try { t = message().Type; dir = message().Dir; } catch (e) {}
        if (t != eTweqType.kTweqTypeJoints || !IsDataSet("PendingOutput"))
            return;

        local forward = GetData("PendingOutput") != 0;
        if (forward != (dir == eTweqDirection.kTweqDirForward))
            return;

        ClearData("PendingOutput");

        local flags = 0;
        if (Property.Possessed(self, "TrapFlags"))
            flags = Property.Get(self, "TrapFlags").tointeger();
        if ((forward && (flags & 4) != 0) || (!forward && (flags & 8) != 0))
            return;
        local sendOn = ((flags & 2) != 0) ? !forward : forward;
        T2BroadcastControl(self, sendOn ? "TurnOn" : "TurnOff");
        if ((flags & 1) != 0)
            Property.SetSimple(self, "Locked", true);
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
    function OnBeginScript() { Physics.SubscribeMsg(self, ePhysScriptMsgType.kContactMsg); }
    function OnEndScript() { Physics.UnsubscribeMsg(self, ePhysScriptMsgType.kContactMsg); }

    function OnSim()
    {
        if (message().starting && Property.Possessed(self, "ConveyorVel") && !IsDataSet("OrigVel"))
            SetData("OrigVel", Property.Get(self, "ConveyorVel"));
    }

    function OnPhysContactCreate()
    {
        local item = 0;
        try { item = message().contactObj; } catch (e) {}
        if (item <= 0 || !Physics.HasPhysics(item) || !Property.Possessed(self, "ConveyorVel"))
            return;

        local speed = Property.Get(self, "ConveyorVel");
        if (speed.x == 0 && speed.y == 0 && speed.z == 0)
            return;

        local yaw = Object.Facing(self).z * 0.0174532925199433;
        local sine = sin(yaw);
        local cosine = cos(yaw);
        local velocity = vector(speed.x * cosine - speed.y * sine,
                                speed.x * sine + speed.y * cosine, speed.z);
        if (item == T2FindPlayer())
            Property.SetSimple(item, "ConveyorVel", velocity);
        else
            Physics.ControlVelocity(item, velocity);
    }

    function OnPhysContactDestroy()
    {
        local item = 0;
        try { item = message().contactObj; } catch (e) {}
        if (item <= 0 || !Object.Exists(item))
            return;
        if (item == T2FindPlayer())
            Property.Remove(item, "ConveyorVel");
        else if (Physics.HasPhysics(item))
            Physics.StopControlVelocity(item);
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
    function OnDoorOpening() { MoveJoints(eTweqDo.kTweqDoReverse); }
    function OnDoorClose() { MoveJoints(eTweqDo.kTweqDoForward); }

    function MoveJoints(direction)
    {
        if (Property.Possessed(self, "CfgTweqJoints"))
            T2TweqControl(self, eTweqType.kTweqTypeJoints, direction);
    }
}

class SlayFind extends SqRootScript
{
    function OnSlain()
    {
        if (Property.Possessed(self, "DarkStat") && (Property.Get(self, "DarkStat") & 4) != 0)
            DarkGame.FoundObject(self);
    }
}

class FrobFind extends SqRootScript
{
    function OnFrobWorldEnd() { T2BroadcastControl(self, "TurnOn"); }
}

class TrapFindSecret extends T2StdTrap
{
    function Trigger(isOn)
    {
        if (isOn && Property.Possessed(self, "DarkStat") && (Property.Get(self, "DarkStat") & 4) != 0)
            DarkGame.FoundObject(self);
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

class TrapRevert extends T2StdTrap
{
    function Trigger(isOn)
    {
        if (IsDataSet("RevertTimer"))
        {
            KillTimer(GetData("RevertTimer"));
            ClearData("RevertTimer");
        }
        local timing = Property.Possessed(self, "ScriptTiming") ? Property.Get(self, "ScriptTiming") : 0;
        if (timing > 0)
            SetData("RevertTimer", SetOneShotTimer("RevertTimer", timing.tofloat() / 1000.0, isOn ? 0 : 1));
        T2BroadcastControl(self, isOn ? "TurnOn" : "TurnOff");
    }

    function OnTimer()
    {
        if (message().name == "RevertTimer")
        {
            ClearData("RevertTimer");
            local data = 0;
            try { data = message().data; } catch (e) {}
            T2BroadcastControl(self, data == 1 ? "TurnOn" : "TurnOff");
        }
        else
        {
            base.OnTimer();
        }
    }
}

class TrapNonFinalComplete extends SqRootScript
{
    function OnBeginScript()
    {
        for (local goal = 0; goal <= 20; ++goal)
        {
            Quest.SubscribeMsg(self, "goal_state_" + goal);
            Quest.SubscribeMsg(self, "goal_visible_" + goal);
        }
    }

    function OnEndScript()
    {
        for (local goal = 0; goal <= 20; ++goal)
        {
            Quest.UnsubscribeMsg(self, "goal_state_" + goal);
            Quest.UnsubscribeMsg(self, "goal_visible_" + goal);
        }
    }

    function OnQuestChange()
    {
        local ready = OnlyFinalGoalsRemain();
        if (ready == IsDataSet("Ready"))
            return;

        if (ready)
            SetData("Ready", true);
        else
            ClearData("Ready");
        T2BroadcastControl(self, ready ? "TurnOn" : "TurnOff");
    }

    function OnlyFinalGoalsRemain()
    {
        for (local goal = 0; goal <= 20; ++goal)
        {
            if (!Quest.Get("goal_visible_" + goal) || Quest.Get("goal_final_" + goal))
                continue;

            local state = Quest.Get("goal_state_" + goal);
            local satisfied = Quest.Get("goal_reverse_" + goal) ? 0 : 1;
            if (state != 2 && state != satisfied)
                return false;
        }
        return true;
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

    function OnPhysEnter()
    {
        local actor = 0;
        try { actor = message().transObj; } catch (e) {}
        if (!actor || !Object.Exists(actor) || !Object.InheritsFrom(actor, "Avatar") ||
            Link.AnyExist("Population", self, actor))
            return;

        local occupied = Link.AnyExist("Population", self);
        Link.Create("Population", self, actor);
        if (!occupied)
            Activate(true, actor);
    }

    function OnPhysExit()
    {
        local actor = 0;
        try { actor = message().transObj; } catch (e) {}
        if (!actor)
            return;
        local occupant = Link.GetOne("Population", self, actor);
        if (!occupant)
            return;

        Link.Destroy(occupant);
        if (!Link.AnyExist("Population", self))
            Activate(false, actor);
    }

    function Activate(entering, actor)
    {
        local eff = T2EvalTrapState(this, entering);
        if (eff == null)
            return;
        local event = eff ? "TurnOn" : "TurnOff";
        Sound.PlayEnvSchema(self, eff ? "Event Activate" : "Event Deactivate", self, actor);

        foreach (link in Link.GetAll("ControlDevice", self))
        {
            local target = LinkDest(link);
            if (eff && Object.InheritsFrom(target, "TeleportTrap") && Locked.IsLocked(target))
                continue;
            PostMessage(target, event);
        }
    }
}

function T2MatchesLinkedRoom(host, room)
{
    if (!room)
        return false;
    foreach (link in Link.GetAll("Route", host))
    {
        local target = LinkDest(link);
        if (room == target || Object.InheritsFrom(room, target))
            return true;
    }
    return false;
}

class TrigRoomObject extends SqRootScript
{
    function OnObjRoomTransit()
    {
        local entered = T2MatchesLinkedRoom(self, message().ToObjId);
        if (entered != T2MatchesLinkedRoom(self, message().FromObjId))
        {
            local eff = T2EvalTrapState(this, entered);
            if (eff != null)
                T2BroadcastControl(self, eff ? "TurnOn" : "TurnOff");
        }
    }
}

class TrigRoomDeposit extends TrigRoomObject
{
    function OnObjRoomTransit()
    {
        local targetRoom = T2MatchesLinkedRoom(self, message().ToObjId);
        SetData("InTargetRoom", targetRoom);
        SetDeposited(targetRoom && !Link.AnyExist("~Contains", self));
    }

    function OnContained()
    {
        if (message().event == eContainsEvent.kContainAdd)
            SetDeposited(false);
        else if (message().event == eContainsEvent.kContainRemove && IsDataSet("InTargetRoom"))
            SetDeposited(GetData("InTargetRoom"));
    }

    function SetDeposited(deposited)
    {
        if (deposited == IsDataSet("Deposited"))
            return;
        if (deposited)
            SetData("Deposited", true);
        else
            ClearData("Deposited");

        local eff = T2EvalTrapState(this, deposited);
        if (eff != null)
            T2BroadcastControl(self, eff ? "TurnOn" : "TurnOff");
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
    function OnHeardIt() { Property.SetSimple(self, "GameName", "Name_WaxBankKey"); }

    function OnContained()
    {
        if (message().container == Object.Named("Player"))
            PostMessage("StartingPoint", "T2EavesWaxChanged");
    }
}

class KillWax extends SqRootScript
{
    function OnContained()
    {
        if (message().event != eContainsEvent.kContainAdd && message().event != eContainsEvent.kContainRemove)
            return;
        T2TweqControl(self, eTweqType.kTweqTypeDelete,
            message().event == eContainsEvent.kContainAdd ? eTweqDo.kTweqDoHalt : eTweqDo.kTweqDoActivate);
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
        local target = 0;
        try { target = message().contactObj; } catch (e) {}
        if (target > 0)
            ActReact.BeginContact(self, target);
    }

    function OnPhysContactDestroy()
    {
        local target = 0;
        try { target = message().contactObj; } catch (e) {}
        if (target > 0)
            ActReact.EndContact(self, target);
    }
}

class Clock extends SqRootScript
{
    function OnSim()
    {
        if (message().starting)
        {
            local mins = Property.Possessed(self, "ScriptTiming") ? Property.Get(self, "ScriptTiming") : 0;
            UpdateHands(mins);
            StartClock();
        }
    }

    function OnFrobWorldEnd()
    {
        local mins = Property.Possessed(self, "ScriptTiming") ? Property.Get(self, "ScriptTiming") : 0;
        SetTime((mins / 60 + 1) * 60);
    }

    function OnTimer()
    {
        if (message().name != "ClockMinute")
            return;
        ClearData("ClockTimer");
        local mins = Property.Possessed(self, "ScriptTiming") ? Property.Get(self, "ScriptTiming") : 0;
        SetTime(mins + 1);
        StartClock();
    }

    function StartClock()
    {
        if (!IsDataSet("ClockTimer"))
            SetData("ClockTimer", SetOneShotTimer("ClockMinute", 60.0));
    }

    function SetTime(setting)
    {
        local minutes = setting % 720;
        Property.SetSimple(self, "ScriptTiming", minutes);
        UpdateHands(minutes);
        if (IsDataSet("ClockTimer"))
        {
            KillTimer(GetData("ClockTimer"));
            ClearData("ClockTimer");
        }
        StartClock();
    }

    function UpdateHands(minutes)
    {
        if (!Property.Possessed(self, "JointPos"))
            Property.Add(self, "JointPos");
        Property.Set(self, "JointPos", "Joint 4", minutes / 2.0);
        Property.Set(self, "JointPos", "Joint 5", (minutes % 60) * 6.0);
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
            if (IsDataSet("InstrumentLastUse") && GetData("InstrumentLastUse") == now)
                return;
            SetData("InstrumentLastUse", now);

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
            else if (Object.InheritsFrom(self, "Harp"))
                schema = "pluck_harp";
            else if (Object.InheritsFrom(self, "Piano"))
                schema = "play_piano";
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
        foreach (link in Link.GetAll("ScriptParams", self, self))
        {
            local location = LinkTools.LinkGetData(link, "");
            if (typeof location != "string")
                continue;
            local divider = location.find(":");
            if (divider == null || divider == 0 || divider == location.len() - 1)
                continue;

            local valid = true;
            foreach (index, character in location)
            {
                if (index != divider && (character < '0' || character > '9'))
                    valid = false;
            }
            if (valid)
                DarkGame.SetAutomapLocationVisited(location.slice(0, divider).tointeger(),
                    location.slice(divider + 1).tointeger());
        }
    }
}

// ============================================================================
// D. AI Reactions
// ============================================================================

class InstantiateSuspicious extends SqRootScript
{
    function OnBeginScript()
    {
        if (Property.Possessed(self, "SuspObj") && !Property.PossessedSimple(self, "SuspObj"))
            Property.CopyFrom(self, "SuspObj", Object.Archetype(self));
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
    function OnBeginScript()
    {
        if (!IsDataSet("NoiseTrack"))
            SetData("NoiseTrack", 0);
    }

    function OnSignalAI()
    {
        local sig = "";
        try { sig = message().signal; } catch (e) {}
        local idx = sig.find("noisemaker");
        if (idx == null)
            return;
        local tail = sig.slice(idx + 10);
        local nm = 0;
        try { nm = tail.tointeger(); } catch (e) { nm = 0; }
        if (nm <= 0 || !Object.Exists(nm))
            return;
        if (!IsDataSet("NoiseTrack") || GetData("NoiseTrack") != nm)
        {
            SetData("NoiseTrack", nm);
            AI.MakeGotoObjLoc(self, nm, 1, 1);
        }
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
            Sound.HaltSchema(self);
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

class ResetLockbox extends SqRootScript
{
    function OnNowUnlocked()
    {
        if (Property.Possessed(self, "CfgTweqBlink"))
            Property.Add(self, "StTweqBlink");
        if (Property.Possessed(self, "StTweqBlink"))
        {
            ActReact.React("tweq_control", 1.0, self, 0, eTweqType.kTweqTypeFlicker, eTweqDo.kTweqDoActivate);
            Property.Set(self, "StTweqBlink", "Cur Time", 0);
            Property.Set(self, "StTweqBlink", "Frame #", 1);
        }
    }

    function OnTweqComplete()
    {
        if (message().Type != eTweqType.kTweqTypeFlicker)
            return;
        if (!Link.AnyExist("~Lock", self))
            return;
        local lockedObj = LinkDest(Link.GetOne("~Lock", self));
        if (lockedObj != 0 && Link.AnyExist("~AIDoor", lockedObj))
            OnNowUnlocked();
        else
            Property.SetSimple(self, "Locked", 1);
    }
}

class HealingWaterFont extends SqRootScript
{
    function SetFontActive(on)
    {
        local msg = on ? "TurnOn" : "TurnOff";
        SendMessage(self, msg);
        if (Link.AnyExist("~ParticleAttachement", self))
            Link.BroadcastOnAllLinks(self, msg, "~ParticleAttachement");
    }

    function OnSim()
    {
        if (message().starting)
        {
            SetData("Charged", 1);
            SetFontActive(true);
        }
    }

    function OnFrobWorldEnd()
    {
        local charged = IsDataSet("Charged") ? GetData("Charged") : 1;
        if (!charged)
            return;
        local frobber = message().Frobber;
        local stim = Object.Named("RestoreStim");
        if (frobber != 0 && stim != 0)
            Damage.Damage(frobber, self, -4, stim);
        SetData("Charged", 0);
        SetFontActive(false);
        SetOneShotTimer("Recharged", 180.0);
    }

    function OnTimer()
    {
        if (message().name == "Recharged")
        {
            SetData("Charged", 1);
            SetFontActive(true);
        }
    }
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

T2_QVAR_OPS <- {
    ['='] = function(cur, arg, rev) { return rev ? 0 : arg; },
    ['!'] = function(cur, arg, rev) { return rev ? (cur & (~arg)) : (cur | arg); },
    ['|'] = function(cur, arg, rev) { return rev ? (cur & (~arg)) : (cur | arg); },
    ['+'] = function(cur, arg, rev) { return rev ? (cur - arg) : (cur + arg); },
    ['-'] = function(cur, arg, rev) { return rev ? (cur + arg) : (cur - arg); },
    ['*'] = function(cur, arg, rev) { return rev ? (arg != 0 ? cur / arg : cur) : (cur * arg); },
    ['/'] = function(cur, arg, rev) { return rev ? (cur * arg) : (arg != 0 ? cur / arg : cur); },
    ['%'] = function(cur, arg, rev) { return (!rev && arg != 0) ? (cur % arg) : cur; },
    ['"'] = function(cur, arg, rev) { return rev ? (cur / 10) : ((cur * 10 + (arg % 10)) % 100000000); },
    ['{'] = function(cur, arg, rev) { return rev ? (cur >> arg) : (cur << arg); },
    ['}'] = function(cur, arg, rev) { return rev ? (cur << arg) : (cur >> arg); },
    ['d'] = function(cur, arg, rev) {
        local r = (arg > 0) ? Data.RandInt(1, arg) : 1;
        return rev ? (cur - r) : (cur + r);
    },
};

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
        local val = (op in T2_QVAR_OPS) ? T2_QVAR_OPS[op](cur, arg, rev) : cur;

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
        local rawArg = expr.slice(1, colon);
        local rhs = T2ParseBase10Int(rawArg);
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
            local modulus = 1;
            local digitsOnly = rawArg.len() > 0;
            for (local i = 0; i < rawArg.len(); ++i)
            {
                if (rawArg[i] < '0' || rawArg[i] > '9')
                {
                    digitsOnly = false;
                    break;
                }
                modulus *= 10;
            }
            if (digitsOnly)
                cond = ((lhs % modulus) == rhs);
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

    function OnBeginScript()
    {
        local res = ParseAndEval();
        if (res != null)
            Quest.SubscribeMsg(self, res[0], 2);
    }

    function OnEndScript()
    {
        local res = ParseAndEval();
        if (res != null)
            Quest.UnsubscribeMsg(self, res[0]);
    }

    function OnSim()
    {
        if (!message().starting)
            return;
        local res = ParseAndEval();
        if (res == null)
            return;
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

// ============================================================================
// F. Thief II / FM Compatibility Helpers
// ============================================================================

// Stock Thief II Creature archetype debug script (no-op in normal gameplay).
class AICheatScript extends SqRootScript {}

// Room-brush script that notifies the player on entry and exit.
class WelcomeRoom extends SqRootScript
{
    function OnPlayerRoomEnter()
    {
        local p = 0;
        try { p = message().MoveObjId; } catch (e) {}
        if (p == 0 || !Object.Exists(p))
            p = T2FindPlayer();
        if (p != 0 && Object.Exists(p))
            PostMessage(p, "Welcome");
    }

    function OnPlayerRoomExit()
    {
        local p = 0;
        try { p = message().MoveObjId; } catch (e) {}
        if (p == 0 || !Object.Exists(p))
            p = T2FindPlayer();
        if (p != 0 && Object.Exists(p))
            PostMessage(p, "Farewell");
    }
}

// Forces a world-frob on ControlDevice-linked targets (or self if unlinked) when turned on.
class TrapFrobber extends SqRootScript
{
    function FrobTarget(oid)
    {
        if (!Object.Exists(oid))
            return;
        try {
            local r = ActReact.GetReactionNamed("frob_obj");
            if (r != 0)
            {
                ActReact.React(r, 1.0, oid, 0);
                return;
            }
        } catch (e) {}

        if (Property.Possessed(oid, "Book"))
        {
            local book = Property.Get(oid, "Book");
            local art = Property.Possessed(oid, "BookArt") ? Property.Get(oid, "BookArt") : "parch";
            if (book != null && book != "")
            {
                try { DarkUI.ReadBook(book, art); return; } catch (e2) {}
            }
        }
        PostMessage(oid, "FrobWorldEnd");
    }

    function HandleTrigger(isOn)
    {
        local eff = T2EvalTrapState(this, isOn, "T2TrapFrobberFired");
        if (eff != true)
            return;
        local links = Link.GetAll("ControlDevice", self);
        if (links != null && links.len() > 0)
        {
            foreach (l in links)
                FrobTarget(LinkDest(l));
        }
        else
        {
            FrobTarget(self);
        }
    }

    function OnTurnOn() { HandleTrigger(true); }
    function OnTurnOff() { HandleTrigger(false); }
}

// ============================================================================
// Weapon Wheel+ (tfwheel.kpf by IanGleeson / Taffer) integration
// Registers Thief II weapons and tools into ::TPWheelRegistry so they appear
// automatically when Weapon Wheel+ is enabled alongside thief_2.kpf.
// ============================================================================
if (!("TPWheelRegistry" in getroottable()))
    ::TPWheelRegistry <- {};

::TPWheelRegistry["t2_vinearrow"] <- {
    key = "tp_vinearrow",
    arch = "VineArrow",
    angle = 180,
    label = "Vine Arrow",
    desc = "Produced by Viktoria's magic. This arrow can take root on grillwork as well as any surface a normal rope arrow could stick in."
};
::TPWheelRegistry["t2_flare"] <- {
    wheel = "tools",
    after = ["flashbomb"],
    key = "tp_flare",
    arch = ["LitFlare", "Flare"],
    label = "Flare",
    desc = "Each flare will illuminate your surroundings for a short period of time."
};
::TPWheelRegistry["t2_flashmine"] <- {
    wheel = "tools",
    after = ["mine", "gasmine"],
    key = "tp_flashmine",
    arch = "FlashMine",
    label = "Flash Mine",
    desc = "This grenade has a proximity sensor, and will produce a blinding flash when approached.",
    works = [2, 2, 2]
};
::TPWheelRegistry["t2_invispotion"] <- {
    wheel = "tools",
    after = ["speedpotion"],
    key = "tp_invispotion",
    arch = "InvisiPotion",
    label = "Invisibility Potion",
    desc = "This potion makes you invisible! Beware that it only lasts a few seconds, and does not make you inaudible."
};
::TPWheelRegistry["t2_slowfall"] <- {
    wheel = "tools",
    after = ["tp_invispotion", "speedpotion"],
    key = "tp_slowfall",
    arch = "SlowFallPotion",
    label = "Slow-fall Potion",
    desc = "This potion arrests some of your downward velocity when taken, and reduces the effect of gravity."
};
::TPWheelRegistry["t2_scoutorb"] <- {
    wheel = "tools",
    after = ["compass"],
    key = "tp_scoutorb",
    arch = "CameraGrenade",
    label = "Scouting Orb",
    desc = "Connects to Garrett's mechanical eye using aetheric vibrations when dropped or thrown, allowing him to see from its location. USE key leaves this view."
};
::TPWheelRegistry["t2_frogegg"] <- {
    wheel = "tools",
    after = ["tp_flashmine", "mine"],
    key = "t2_frogegg",
    arch = "FrogEgg",
    label = "Frogbeast Egg",
    desc = "Smuggled into the city at great expense by Viktoria's agents, these items will burst soggily when thrown and produce a frog-beast, who will ally with you.",
    works = [2, 2, 1]
};
::TPWheelRegistry["t2_explosivecharge"] <- {
    wheel = "tools",
    after = ["t2_frogegg", "mine"],
    key = "t2_explosivecharge",
    arch = "ExplosiveCharge",
    label = "Explosive Charge",
    desc = "A Mechanist explosive charge."
};
::TPWheelRegistry["t2_healingfruit"] <- {
    wheel = "tools",
    after = ["healingpotion"],
    key = "t2_healingfruit",
    arch = "HealingFruit",
    label = "Healing Fruit",
    desc = "Restores a small amount of health when eaten."
};
