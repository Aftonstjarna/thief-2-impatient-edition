// Missions 7, 8, and 9 Mission-Specific Scripts for Thief II (Thief1Remastered Engine 4.9)

// ============================================================================
// MISSION 7: Life of the Party
// ============================================================================

function T2KillRandomLinkedAIs(owner, count)
{
    for (local i = 0; i < count; i++)
    {
        local links = [];
        foreach (lnk in Link.GetAll("ControlDevice", owner))
            links.append(LinkDest(lnk));
        if (links.len() == 0)
            break;
        local pick = Data.RandInt(1, links.len()) - 1;
        local ai = links[pick];
        local items = [];
        foreach (clnk in Link.GetAll("Contains", ai))
            items.append(LinkDest(clnk));
        foreach (it in items)
        {
            if (it != 0 && Object.Exists(it))
                Object.Destroy(it);
        }
        if (ai != 0 && Object.Exists(ai))
            Object.Destroy(ai);
    }
}

class AIKillerHX extends SqRootScript
{
    function OnSim()
    {
        if (!message().starting)
            return;
        local diff = Quest.Get("difficulty");
        if (diff == 0)
            return;
        local n = (diff == 2) ? Quest.Get("hx_kill_x") : Quest.Get("hx_kill_h");
        T2KillRandomLinkedAIs(self, n);
    }
}

class AIKillerLong extends SqRootScript
{
    function OnSim()
    {
        if (!message().starting)
            return;
        local diff = Quest.Get("difficulty");
        local n = (diff == 2) ? Quest.Get("long_kill_x") : (diff == 1 ? Quest.Get("long_kill_h") : Quest.Get("long_kill_n"));
        T2KillRandomLinkedAIs(self, n);
    }
}

class AIKillerWork extends SqRootScript
{
    function OnSim()
    {
        if (!message().starting)
            return;
        local diff = Quest.Get("difficulty");
        local n = (diff == 2) ? Quest.Get("work_kill_x") : (diff == 1 ? Quest.Get("work_kill_h") : Quest.Get("work_kill_n"));
        T2KillRandomLinkedAIs(self, n);
    }
}

class CameraKiller extends SqRootScript
{
    function OnSim()
    {
        if (!message().starting)
            return;
        local diff = Quest.Get("difficulty");
        local count = (diff == 2) ? Quest.Get("cam_kill_x") : (diff == 1 ? Quest.Get("cam_kill_h") : Quest.Get("cam_kill_n"));
        local turretArch = Object.Named("Turret");
        local switchArch = Object.Named("Switches");

        for (local i = 0; i < count; i++)
        {
            local cams = [];
            foreach (lnk in Link.GetAll("ControlDevice", self))
                cams.append(LinkDest(lnk));
            if (cams.len() == 0)
                break;
            local cam = cams[Data.RandInt(1, cams.len()) - 1];
            local toDestroy = [];
            foreach (lnk in Link.GetAll("ControlDevice", cam))
            {
                local dst = LinkDest(lnk);
                if (turretArch != 0 && Object.InheritsFrom(dst, turretArch))
                    toDestroy.append(dst);
            }
            foreach (lnk in Link.GetAll("~ControlDevice", cam))
            {
                local dst = LinkDest(lnk);
                if (switchArch != 0 && Object.InheritsFrom(dst, switchArch))
                    toDestroy.append(dst);
            }
            foreach (lnk in Link.GetAll("ScriptParams", cam))
                toDestroy.append(LinkDest(lnk));
            foreach (obj in toDestroy)
            {
                if (obj != 0 && Object.Exists(obj))
                    Object.Destroy(obj);
            }
            if (cam != 0 && Object.Exists(cam))
                Object.Destroy(cam);
        }
    }
}

class DiffBasedKeyDst extends SqRootScript
{
    function OnSim()
    {
        if (message().starting && Quest.Get("difficulty") >= 1)
            Property.Set(self, "KeyDst", "LockID", 9);
    }
}

class DoorTranslator extends SqRootScript
{
    function OnTurnOn() { Link.BroadcastOnAllLinks(self, "TrapLock", "ControlDevice"); }
    function OnTurnOff() { Link.BroadcastOnAllLinks(self, "TrapUnlock", "ControlDevice"); }
}

class TrapDoorLock extends SqRootScript
{
    function OnMessage()
    {
        local m = message().message.tolower();
        if (m == "traplock")
            Property.SetSimple(self, "Locked", 1);
        else if (m == "trapunlock")
            Property.SetSimple(self, "Locked", 0);
    }
}

class FrobTracker extends SqRootScript
{
    function OnSim()
    {
        if (message().starting)
        {
            SetData("TimesFrobbed", 0);
            SetOneShotTimer("OpenSesame", 28800.0);
        }
    }

    function OnMessage()
    {
        if (message().message.tolower() == "ivebeenfrobbed")
        {
            local n = (IsDataSet("TimesFrobbed") ? GetData("TimesFrobbed").tointeger() : 0) + 1;
            SetData("TimesFrobbed", n);
            if (n == 60)
                Link.BroadcastOnAllLinks(self, "TurnOn", "ControlDevice");
        }
    }

    function OnTimer()
    {
        if (message().name == "OpenSesame")
            Link.BroadcastOnAllLinks(self, "TurnOn", "ControlDevice");
    }
}

class IveBeenFrobbed extends SqRootScript
{
    function OnFrobWorldEnd()
    {
        Link.BroadcastOnAllLinks(self, "IveBeenFrobbed", "ControlDevice");
    }
}

class NaggingLever extends SqRootScript
{
    function OnSim()
    {
        if (message().starting)
        {
            SetData("Interval", 10.0);
            SetOneShotTimer("Ping", 10.0);
            SetOneShotTimer("ComputeDistance", 0.1);
        }
    }

    function OnTimer()
    {
        local nm = message().name;
        if (nm == "Ping")
        {
            if (Property.Possessed(self, "StTweqJoints"))
            {
                local anims = Property.Get(self, "StTweqJoints", "AnimS").tointeger();
                if (anims == 2)
                    Link.BroadcastOnAllLinks(self, "TurnOn", "ControlDevice");
                else if (anims == 0)
                    Link.BroadcastOnAllLinks(self, "TurnOff", "ControlDevice");
            }
            local iv = IsDataSet("Interval") ? GetData("Interval").tofloat() : 10.0;
            SetOneShotTimer("Ping", iv);
        }
        else if (nm == "ComputeDistance")
        {
            local p = Object.Named("Player");
            local iv = 10.0;
            if (p != 0 && (Object.Position(self) - Object.Position(p)).Length() < 50.0)
                iv = 0.1;
            SetData("Interval", iv);
            SetOneShotTimer("ComputeDistance", 10.0);
        }
    }
}

class SmoothRelay extends SqRootScript
{
    function OnSim()
    {
        if (message().starting)
            SetData("State", "Normal");
    }

    function OnTurnOn()
    {
        if (!IsDataSet("State") || GetData("State") == "Normal")
        {
            SetData("State", "SmoothingData");
            SetOneShotTimer("SmoothOver", 0.25);
        }
    }

    function OnTurnOff()
    {
        SetData("State", "Normal");
    }

    function OnTimer()
    {
        if (message().name == "SmoothOver" && IsDataSet("State") && GetData("State") == "SmoothingData")
            Link.BroadcastOnAllLinks(self, "TurnOn", "ControlDevice");
    }
}

class GuardSummoner extends SqRootScript
{
    function OnTurnOn()
    {
        foreach (lnk in Link.GetAll("ControlDevice", self))
        {
            local dst = LinkDest(lnk);
            if (dst != 0 && Object.Exists(dst))
                PostMessage(dst, "ComeARunnin");
        }
    }
}

class SummonableGuard extends SqRootScript
{
    function NextDest()
    {
        if (Link.AnyExist("Route", self))
            return LinkDest(Link.GetOne("Route", self));
        return 0;
    }

    function DestroyRoutes()
    {
        local routes = [];
        foreach (lnk in Link.GetAll("Route", self))
            routes.append(lnk);
        foreach (lnk in routes)
            Link.Destroy(lnk);
    }

    function OnMessage()
    {
        if (message().message.tolower() == "comearunnin")
        {
            local source = message().from;
            if (source == 0 || !Object.Exists(source) || Property.Get(self, "AI_Mode") == eAIMode.kAIM_Dead)
                return;
            if (!Link.AnyExist("Route", self, source))
                Link.Create("Route", self, source);
            if (IsDataSet("DeclampTimer"))
            {
                KillTimer(GetData("DeclampTimer"));
                ClearData("DeclampTimer");
            }
            if (!IsDataSet("DelayTimer"))
                SetData("DelayTimer", SetOneShotTimer("Delay", 1.5));
        }
    }

    function OnTimer()
    {
        local nm = message().name;
        if (nm == "Delay")
        {
            ClearData("DelayTimer");
            local dest = NextDest();
            if (dest != 0 && Property.Get(self, "AI_Mode") != eAIMode.kAIM_Dead)
            {
                Property.Set(self, "AI_AlertCap", "Min level", 3);
                AI.MakeGotoObjLoc(self, dest, eAIScriptSpeed.kFast, eAIActionPriority.kNormalPriorityAction);
            }
        }
        else if (nm == "Declamp")
        {
            ClearData("DeclampTimer");
            Property.Set(self, "AI_AlertCap", "Min level", 0);
        }
    }

    function OnObjActResult()
    {
        local dest = NextDest();
        if (dest != 0 && message().action == 1 && message().result == 0 && message().target == dest &&
            Link.AnyExist("Route", dest))
        {
            local next = LinkDest(Link.GetOne("Route", dest));
            DestroyRoutes();
            if (next != 0)
            {
                Link.Create("Route", self, next);
                AI.MakeGotoObjLoc(self, next, eAIScriptSpeed.kFast, eAIActionPriority.kNormalPriorityAction);
            }
        }
        else
        {
            DestroyRoutes();
            if (IsDataSet("DeclampTimer"))
                KillTimer(GetData("DeclampTimer"));
            SetData("DeclampTimer", SetOneShotTimer("Declamp", 8.0));
        }
    }
}

class HackOnConvDone extends SqRootScript
{
    function OnConversationDone()
    {
        Property.SetSimple(self, "AI_Patrol", 1);
        foreach (lnk in Link.GetAll("ScriptParams", self))
        {
            local dst = LinkDest(lnk);
            if (dst != 0 && Object.Exists(dst))
                Link.Create("AIWatchObj", self, dst);
        }
    }
}

class HackTrigSchemaDone extends SqRootScript
{
    function OnTurnOn()
    {
        if (Property.Possessed(self, "ScriptTiming"))
            SetOneShotTimer("TrigNow", Property.Get(self, "ScriptTiming").tofloat());
    }

    function OnTimer()
    {
        if (message().name == "TrigNow")
            Link.BroadcastOnAllLinks(self, "TurnOn", "ControlDevice");
    }
}

class LobbyCamera extends SqRootScript
{
    function OnSlain()
    {
        Link.BroadcastOnAllLinks(self, "TurnOn", "ControlDevice");
        SetOneShotTimer("Deactivate", 60.0);
    }

    function OnTimer()
    {
        if (message().name == "Deactivate")
            Link.BroadcastOnAllLinks(self, "TurnOff", "ControlDevice");
    }
}

class LootVO extends SqRootScript
{
    function OnContainer()
    {
        if (GetTime() > 0.0 && message().containee != 0 && Property.Possessed(message().containee, "Loot"))
        {
            local vo = Object.Named("gar0703");
            if (vo != 0)
                Sound.PlayVoiceOver(self, vo);
        }
    }
}

// ============================================================================
// MISSION 8: Trace the Courier
// ============================================================================

class Conspirator extends SqRootScript
{
    function HaveNote()
    {
        local note = Object.Named("TheNote");
        if (note == 0)
            return 0;
        foreach (lnk in Link.GetAll("Contains", self))
        {
            if (LinkDest(lnk) == note)
                return note;
        }
        return 0;
    }

    function LockNoteIfAlive()
    {
        local note = HaveNote();
        local mode = Property.Possessed(self, "AI_Mode") ? Property.Get(self, "AI_Mode").tointeger() : 5;
        local mp = Object.Named("MostlyFrobInert");
        if (note != 0 && mode != 5 && mp != 0 && !Object.HasMetaProperty(note, mp))
            Object.AddMetaProperty(note, mp);
    }
}

class Courier extends Conspirator
{
    function OnSim()
    {
        if (message().starting)
            LockNoteIfAlive();
    }

    function OnAIModeChange()
    {
        if (message().mode == 5)
        {
            local note = HaveNote();
            local mp = Object.Named("MostlyFrobInert");
            if (note != 0 && mp != 0 && Object.HasMetaProperty(note, mp))
                Object.RemoveMetaProperty(note, mp);
        }
    }

    function OnHighAlert()
    {
        if (HaveNote() != 0)
            Quest.Set("GOAL_STATE_0", 3, 0);
    }

    function OnMessage()
    {
        if (message().message.tolower() == "reached")
        {
            local chance = 0;
            try { chance = message().data.tointeger(); } catch (e) {}
            local roll = Data.RandInt(0, 100);
            Reply(chance >= roll ? 1 : 0);
        }
    }
}

class Moseley extends Conspirator
{
    function OnMessage()
    {
        if (message().message.tolower() == "stakeout")
        {
            foreach (lnk in Link.GetAll("ScriptParams", self))
            {
                local delayMs = LinkTools.LinkGetData(lnk, "").tointeger();
                local dst = LinkDest(lnk);
                if (dst != 0 && Object.Exists(dst))
                    SetOneShotTimer("StakeoutFire", delayMs.tofloat() / 1000.0, dst);
            }
            Reply(1);
        }
    }

    function OnTimer()
    {
        if (message().name == "StakeoutFire")
        {
            local dst = message().data.tointeger();
            if (dst != 0 && Object.Exists(dst))
                PostMessage(dst, "TurnOn");
        }
    }

    function OnAIModeChange()
    {
        if ((message().mode == 4 || message().mode == 5) && HaveNote() != 0)
            Quest.Set("GOAL_STATE_0", 3, 0);
    }

    function OnAlertness()
    {
        if (message().level == eAIScriptAlertLevel.kHighAlert)
            OnHighAlert();
    }

    function OnHighAlert()
    {
        if (HaveNote() != 0)
            Quest.Set("GOAL_STATE_0", 3, 0);
    }
}

class GoalScroll extends SqRootScript
{
    function OnSim()
    {
        if (message().starting)
        {
            SetData("Dropped", 0);
            SetOneShotTimer("DistCheck", 3.0);
        }
    }

    function OnFrobInvEnd()
    {
        local aborted = false;
        try { aborted = message().Abort; } catch (e) {}
        if (!aborted && message().Frobber == Object.Named("Player"))
        {
            Quest.Set("GOAL_STATE_1", 1, 0);
            SetOneShotTimer("ReadNoteVO", 0.1);
        }
    }

    function OnContained()
    {
        local c = message().container;
        if (message().event == 3)
        {
            if (c != 0 && !Object.InheritsFrom(c, "Avatar") && !Object.RenderedThisFrame(c))
                Object.Teleport(self, vector(0, 0, 0), vector(0, 0, 0), c);
            if (!Physics.HasPhysics(self))
            {
                if (Object.Exists("M-LetterDims"))
                    Property.CopyFrom(self, "PhysType", "M-LetterDims");
                else
                    Property.Add(self, "PhysType");
            }
            local mp = Object.Named("MostlyFrobInert");
            if (mp != 0 && Object.HasMetaProperty(self, mp))
                Object.RemoveMetaProperty(self, mp);
        }
        else
        {
            if (c != 0 && Property.Possessed(c, "AI") && Link.AnyExist("~Contains", self))
                LinkTools.LinkSetData(Link.GetOne("~Contains", self), "", -3);
        }
    }

    function OnWorldSelect()
    {
        local vo = Object.Named("gar0802");
        if (vo != 0)
            Sound.PlayVoiceOver(self, vo);
    }

    function OnTimer()
    {
        local nm = message().name;
        if (nm == "DistCheck")
        {
            if (Quest.Get("GOAL_STATE_0") != 0)
                return;
            local maxDist = Property.Possessed(self, "ScriptTiming") ? Property.Get(self, "ScriptTiming").tointeger() : 100;
            Property.SetSimple(self, "ScriptTiming", maxDist);
            local pos = Object.Position(self);
            if (Link.AnyExist("~Contains", self))
            {
                local holder = LinkDest(Link.GetOne("~Contains", self));
                if (holder != 0 && Object.Exists(holder))
                    pos = Object.Position(holder);
            }
            local player = Object.Named("Player");
            if (player != 0 && (pos - Object.Position(player)).Length() > maxDist.tofloat())
                Quest.Set("GOAL_STATE_0", 3, 0);
            else
                SetOneShotTimer("DistCheck", 3.0);
        }
        else if (nm == "ReadNoteVO")
        {
            local vo = Object.Named("gar0804");
            if (vo != 0)
                Sound.PlayVoiceOver(self, vo);
        }
    }
}

class MawPortal extends SqRootScript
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
        local who = message().transObj;
        if (who == 0 || !Object.Exists(who))
            return;
        if (Object.InheritsFrom(who, "Avatar"))
        {
            Quest.Set("EndingTime", 0, 0);
            if (Quest.Get("GOAL_STATE_0") == 0)
                Quest.Set("GOAL_STATE_0", 1, 0);
            for (local i = 0; i < 16; i++)
            {
                local gs = "GOAL_STATE_" + i;
                if (!Quest.Exists(gs))
                    break;
                if (Quest.Get("GOAL_REVERSE_" + i) == 0 && Quest.Get("GOAL_OPTIONAL_" + i) == 0 && Quest.Get(gs) == 0)
                    Quest.Set(gs, 3, 0);
            }
        }
        else if (Object.InheritsFrom(who, "Creature"))
        {
            PostMessage(who, "PortalFade");
        }
    }
}

class PickPocketGoalScript extends SqRootScript
{
    function TargetCount()
    {
        local d = IsDataSet("DiffLevel") ? GetData("DiffLevel").tointeger() : Quest.Get("difficulty");
        return Quest.Get("QPickPocketTarget" + d);
    }

    function IsValidTarget(item)
    {
        if (item <= 0 || !Object.Exists(item) || !Link.AnyExist("~Contains", item))
            return false;
        local lnk = Link.GetOne("~Contains", item);
        local ctype = LinkTools.LinkGetData(lnk, "").tointeger();
        if (ctype != -3 && ctype != -1)
            return false;
        if (!Property.Possessed(item, "FrobInfo") || (Property.Get(item, "FrobInfo", "World Action").tointeger() & 1) == 0)
            return false;
        local holder = LinkDest(lnk);
        if (holder == 0 || (Property.Possessed(holder, "AI_Mode") && Property.Get(holder, "AI_Mode").tointeger() == 5))
            return false;
        return true;
    }

    function RemainingCount()
    {
        local cnt = 0;
        foreach (lnk in Link.GetAll("Contains", 0, 0))
        {
            if (IsValidTarget(LinkDest(lnk)))
                cnt++;
        }
        return cnt;
    }

    function Evaluate()
    {
        local want = TargetCount();
        if (want <= 0 || Quest.Get("pickpockstat") == 1)
            return;
        local picked = Quest.Get("DrSPocketOk");
        local left = RemainingCount();
        if (picked >= want)
            Quest.Set("pickpockstat", 1, 0);
        else if (left + picked < want)
            Quest.Set("pickpockstat", -1, 0);
    }

    function OnDifficulty() { SetData("DiffLevel", message().difficulty); }

    function OnBeginScript()
    {
        if (!IsDataSet("DiffLevel"))
            SetData("DiffLevel", Quest.Get("difficulty"));
        if (!IsDataSet("AllowedCheck"))
            SetData("AllowedCheck", 0);
    }

    function OnSim()
    {
        if (message().starting)
            SetOneShotTimer("verifypockets", 5.0);
    }

    function OnContainer()
    {
        if (IsDataSet("AllowedCheck") && GetData("AllowedCheck").tointeger() == 1)
            Evaluate();
    }

    function OnTimer()
    {
        if (message().name == "verifypockets")
        {
            Evaluate();
            SetData("AllowedCheck", 1);
            SetOneShotTimer("verifypockets", 5.0);
        }
    }
}

class StickingPoint extends SqRootScript
{
    function OnTurnOff()
    {
        local pagan = Object.Named("ThePagan");
        if (pagan != 0 && Object.Exists(pagan) && !Link.AnyExist("AIWatchObj", pagan, self))
            Link.Create("AIWatchObj", pagan, self);
    }

    function OnTurnOn()
    {
        local pagan = Object.Named("ThePagan");
        if (pagan != 0 && Object.Exists(pagan))
            Link.DestroyMany("AIWatchObj", pagan, self);
    }
}

class ThePagan extends Conspirator
{
    function StartBleeding()
    {
        if (IsDataSet("Bleeding"))
            return;
        SetData("Bleeding", 1);

        local maw = Object.Named("MawPatrol");
        local conv = 0;
        local note = HaveNote();

        ActReact.React("tweq_control", 1.0, self, 0, eTweqType.kTweqTypeEmitter, eTweqDo.kTweqDoActivate);
        Property.SetSimple(self, "AI_Team", 1);
        Link.DestroyMany("~AIAttack", self, 0);
        Link.DestroyMany("~AIAwareness", self, 0);

        local mpAlert = Object.Named("M-AlertCapHigh");
        local mpNonHos = Object.Named("M-M8NonHostile");
        foreach (lnk in Link.GetAll("ScriptParams", self))
        {
            local actor = LinkDest(lnk);
            if (actor == 0 || !Object.Exists(actor))
                continue;
            if (mpAlert != 0 && Object.HasMetaProperty(actor, mpAlert))
                Object.RemoveMetaProperty(actor, mpAlert);
            if (mpNonHos != 0 && Object.HasMetaProperty(actor, mpNonHos))
                Object.RemoveMetaProperty(actor, mpNonHos);
            Property.Set(actor, "AI_Alertness", "Level", 0);
            Property.Set(actor, "AI_Alertness", "Peak", 0);
            if (Link.AnyExist("~AIConversationActor", actor))
                conv = LinkDest(Link.GetOne("~AIConversationActor", actor));
            if (Link.AnyExist("Route", actor))
            {
                local dest = LinkDest(Link.GetOne("Route", actor));
                if (dest != 0 && Link.AnyExist("AIPatrol", dest))
                {
                    Link.DestroyMany("AICurrentPatrol", actor, 0);
                    Link.Create("AICurrentPatrol", actor, dest);
                    Property.SetSimple(actor, "AI_Patrol", 1);
                }
                else if (dest != 0)
                {
                    Property.Set(actor, "AI_IdleOrgn", "Original Location", Object.Position(dest));
                    Property.Set(actor, "AI_IdleOrgn", "Original Facing", Object.Facing(dest).z);
                    Property.SetSimple(actor, "AI_IdlRetOrg", 1);
                }
            }
        }

        if (conv != 0)
            AI.StartConversation(conv);
        if (note != 0 && Property.Possessed(note, "ScriptTiming"))
            Property.SetSimple(note, "ScriptTiming", Property.Get(note, "ScriptTiming").tointeger() + 400);

        local fleeArch = Object.Named("M-OnlyFlee");
        if (fleeArch != 0 && Property.Possessed(fleeArch, "AI_FleeConds"))
            Property.CopyFrom(self, "AI_FleeConds", fleeArch);

        Link.DestroyMany("AIFleeTo", self, 0);
        Link.DestroyMany("AICurrentPatrol", self, 0);
        if (maw != 0 && Object.Exists(maw))
        {
            Link.Create("AIFleeTo", self, maw);
            Link.Create("AICurrentPatrol", self, maw);
        }
        local stim = Object.Named("WeaponStim");
        if (stim != 0)
            Damage.Damage(self, self, 1, stim);
    }

    function OnAIModeChange()
    {
        if (message().mode == 5)
            Quest.Set("GOAL_STATE_0", 3, 0);
        else if (message().mode == 4 && HaveNote() != 0)
            Quest.Set("GOAL_STATE_0", 3, 0);
    }

    function OnAlertness()
    {
        if (message().level == eAIScriptAlertLevel.kHighAlert)
            OnHighAlert();
    }

    function OnHighAlert()
    {
        if (!IsDataSet("AttackStarted"))
            Quest.Set("GOAL_STATE_0", 3, 0);
    }

    function OnDamage()
    {
        local culprit = message().culprit;
        if (culprit != 0 && Object.Exists(culprit))
        {
            if (Link.AnyExist("~CulpableFor", culprit))
                culprit = LinkDest(Link.GetOne("~CulpableFor", culprit));
            if (culprit != 0 && Object.InheritsFrom(culprit, "Mechanist"))
                StartBleeding();
        }
    }

    function OnContainer()
    {
        if (message().containee == Object.Named("TheNote") && message().event == 2)
        {
            if (Quest.Get("GOAL_STATE_1") == 0)
                Quest.Set("GOAL_STATE_1", 3, 0);
            local lb = Object.Named("CemGateLookback");
            if (lb != 0 && Object.Exists(lb))
                Link.Create("AIWatchObj", self, lb);
        }
    }

    function OnMessage()
    {
        local m = message().message.tolower();
        local fail = false;
        if (m == "wantnote")
        {
            local note = Object.Named("TheNote");
            if (note != 0 && Object.Exists(note))
            {
                if (Link.AnyExist("~Contains", note))
                {
                    fail = true;
                    Reply(0);
                }
                else
                {
                    Reply(1);
                    SetOneShotTimer("CheckGotNote", 30.0);
                }
            }
            else
            {
                Reply(0);
            }
        }
        else if (m == "portalfade")
        {
            local stasis = Object.Named("M-AI-Stasis");
            local patrol = Object.Named("M-DoesPatrol");
            if (stasis != 0)
                Object.AddMetaProperty(self, stasis);
            if (patrol != 0 && Object.HasMetaProperty(self, patrol))
                Object.RemoveMetaProperty(self, patrol);
            Property.SetSimple(self, "RenderAlpha", 1.0);
            PostMessage(self, "PhantomEnd");
            SetOneShotTimer("TPort", 2.0);
        }
        else if (m == "notegone")
        {
            fail = true;
        }
        else if (m == "jigup")
        {
            local player = Object.Named("Player");
            if (Object.RenderedThisFrame(self) || (player != 0 && (Object.Position(self) - Object.Position(player)).Length() < 40.0))
                fail = true;
        }
        else if (m == "startattack")
        {
            SetData("AttackStarted", 1);
            Property.SetSimple(self, "AI_Team", 3);
            Link.BroadcastOnAllLinks(self, "TurnOn", "ControlDevice");
            foreach (lnk in Link.GetAll("ScriptParams", self))
            {
                local actor = LinkDest(lnk);
                if (actor != 0 && Object.Exists(actor))
                    AI.Signal(actor, "StartAttack");
            }
            SetOneShotTimer("Bleed", 15.0);
            Reply(1);
        }
        else if (m == "haveigotnote")
        {
            Reply(Object.Exists(HaveNote()) ? 1 : 0);
        }

        if (fail)
        {
            Quest.Set("EndingTime", 8, 0);
            Quest.Set("GOAL_STATE_0", 3, 0);
            Reply(1);
        }
    }

    function OnTimer()
    {
        local nm = message().name;
        if (nm == "TPort")
        {
            local note = HaveNote();
            if (note != 0 && Object.Exists(note))
            {
                Object.Destroy(note);
                if (Quest.Get("GOAL_STATE_1") == 0)
                    Quest.Set("GOAL_STATE_1", 3, 0);
            }
            Object.Destroy(self);
        }
        else if (nm == "CheckGotNote")
        {
            if (HaveNote() == 0)
            {
                Quest.Set("EndingTime", 0, 0);
                Quest.Set("GOAL_STATE_0", 3, 0);
            }
        }
        else if (nm == "Bleed")
        {
            StartBleeding();
        }
    }
}

// ============================================================================
// MISSION 9: Blackmail
// ============================================================================

class OhMyGod extends SqRootScript
{
    function OnMessage()
    {
        if (message().message.tolower() == "ohmygod")
        {
            Quest.Set("GOAL_VISIBLE_2", 1, 0);
            Quest.Set("GOAL_STATE_1", 2, 0);
        }
    }
}
