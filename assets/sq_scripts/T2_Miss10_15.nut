// Missions 10, 12, 13, and 15 Mission-Specific Scripts for Thief II (Thief1Remastered Engine 4.9)

// ============================================================================
// MISSION 10: Life of the Party -> wait no, M10 Kidnap!
// ============================================================================

class FixLootGoal extends SqRootScript
{
    function OnDifficulty()
    {
        if (Property.Possessed(self, "TrapQVar"))
        {
            local gnum = Property.Get(self, "TrapQVar").tointeger();
            local qname = "goal_loot_" + gnum;
            local total = Quest.Get("total_loot");
            local cur = Quest.Get(qname);
            Quest.Set(qname, cur + total, 0);
        }
    }
}

class DewDropDoll extends SqRootScript
{
    function Ghost()
    {
        foreach (lnk in Link.GetAll("ScriptParams", self))
        {
            if (LinkTools.LinkGetData(lnk, "") == "myghost")
                return LinkDest(lnk);
        }
        return 0;
    }

    function Carrier()
    {
        if (Link.AnyExist("~Contains", self))
            return LinkDest(Link.GetOne("~Contains", self));
        return 0;
    }

    function ShouldActivate()
    {
        if (IsDataSet("Activated") && GetData("Activated").tointeger() == 1)
            return false;
        local c = Carrier();
        if (c == 0 || !Object.Exists(c) || !Link.AnyExist("~AIAttack", c))
            return false;

        local mechCount = 0;
        local inRange = false;
        local mechArch = Object.Named("Mechanist");
        local cPos = Object.Position(c);

        foreach (lnk in Link.GetAll("~AIAttack", c))
        {
            local atk = LinkDest(lnk);
            if (atk != 0 && mechArch != 0 && Object.InheritsFrom(atk, mechArch))
            {
                mechCount++;
                if ((cPos - Object.Position(atk)).Length() < 10.0)
                    inRange = true;
            }
        }
        return mechCount >= 2 && inRange;
    }

    function Activate()
    {
        local ghost = Ghost();
        local c = Carrier();
        if (ghost == 0 || c == 0)
            return;
        Object.Teleport(ghost, vector(0.0, 0.0, 5.0), vector(0.0, 0.0, 0.0), c);
        DrkPowerups.TriggerWorldFlash(ghost);
        SendMessage(ghost, "PowerOn");
    }

    function OnSim()
    {
        if (message().starting)
        {
            SetData("Activated", 0);
            SetOneShotTimer("Protector", 3.0);
        }
    }

    function OnTimer()
    {
        if (message().name != "Protector")
            return;
        if (ShouldActivate())
        {
            Activate();
            SetData("Activated", 1);
        }
        else
        {
            SetOneShotTimer("Protector", 3.0);
        }
    }
}

class DewDropGhost extends SqRootScript
{
    function CutLight()
    {
        if (Property.Possessed(self, "SelfLit"))
        {
            local sl = (Property.Get(self, "SelfLit").tofloat() * 0.9).tointeger();
            Property.SetSimple(self, "SelfLit", sl);
        }
        if (Property.Possessed(self, "RenderAlpha"))
        {
            local ra = Property.Get(self, "RenderAlpha").tofloat() * 0.9;
            Property.SetSimple(self, "RenderAlpha", ra);
        }
    }

    function OnMessage()
    {
        if (message().message.tolower() == "poweron")
        {
            local schema = Object.Named("pg31001c");
            if (schema != 0)
            {
                if (!Sound.PlaySchemaAtLocation(self, schema, Object.Position(self)))
                    Sound.PlaySchemaAtObject(self, schema, self);
            }
            SetOneShotTimer("CutLight", 1.0);
            SetOneShotTimer("ByeBye", 24.0);
        }
    }

    function OnTimer()
    {
        local nm = message().name;
        if (nm == "CutLight")
        {
            CutLight();
            SetOneShotTimer("CutLight", 1.0);
        }
        else if (nm == "ByeBye")
        {
            Object.Destroy(self);
        }
    }
}

// ============================================================================
// MISSIONS 12 & 13: Casing the Joint & Masks
// ============================================================================

class SetupCampaignQVars extends SqRootScript
{
    function PromoteToCampaign(qname)
    {
        local val = Quest.Get(qname);
        Quest.Delete(qname);
        Quest.Set(qname, val, 1);
    }

    function OnDifficulty()
    {
        local books = Quest.Get("LibBooks");
        Quest.Set("LibBooks", books, 1);
        PromoteToCampaign("GOAL_STATE_3");
        PromoteToCampaign("GOAL_VISIBLE_4");
    }

    function OnSim()
    {
        if (!message().starting && Quest.Get("GOAL_STATE_4") != 1)
        {
            local vis = Quest.Get("GOAL_VISIBLE_4");
            Quest.Delete("GOAL_VISIBLE_4");
            Quest.Set("GOAL_VISIBLE_4", vis, 0);
        }
    }
}

class M13Goals extends SqRootScript
{
    function OnContainer()
    {
        if (self != Object.Named("Player") ||
            (message().event != eContainsEvent.kContainAdd && message().event != eContainsEvent.kContainCombine))
            return;
        local obj = message().containee;
        if (obj == 0)
            return;

        if (obj == Quest.Get("goal_target_4"))
        {
            Quest.Set("GOAL_STATE_3", 1, 0);
            Quest.Set("GOAL_STATE_4", 1, 0);
            return;
        }
        if (!Property.Possessed(obj, "CombineType"))
            return;

        local ctype = Property.Get(obj, "CombineType").tostring();
        if (ctype == "LCMaskSpecial")
        {
            Quest.Set("GOAL_STATE_1", 1, 0);
            PostMessage(self, "T2CombineSpecialMask", obj);
        }
        else if (ctype == "LCMask")
        {
            PostMessage(self, "T2CountMasks");
        }
        else if (ctype == "Cultivator")
        {
            Quest.Set("GOAL_STATE_4", 1, 0);
            Quest.Set("GOAL_STATE_3", 1, 0);
        }
    }

    function OnT2CombineSpecialMask()
    {
        local obj = message().data;
        if (obj != 0 && Object.Exists(obj) && Link.AnyExist("Contains", self, obj) &&
            Property.Possessed(obj, "CombineType") && Property.Get(obj, "CombineType").tostring() == "LCMaskSpecial")
        {
            local slot = Container.IsHeld(self, obj);
            Property.SetSimple(obj, "CombineType", "LCMask");
            Container.Remove(obj, self);
            Container.Add(obj, self, slot, 1);
        }
        PostMessage(self, "T2CountMasks");
    }

    function OnT2CountMasks()
    {
        local count = 0;
        foreach (lnk in Link.GetAll("Contains", self))
        {
            local item = LinkDest(lnk);
            if (Property.Possessed(item, "CombineType") && Property.Get(item, "CombineType").tostring() == "LCMask")
                count += Property.Possessed(item, "StackCount") ? Property.Get(item, "StackCount").tointeger() : 1;
        }
        if (count > 0)
            Quest.Set("GOAL_STATE_0", 1, 0);
        if (count >= 3)
            Quest.Set("GOAL_STATE_2", 1, 0);
    }
}

class InvCache extends SqRootScript
{
    function ClearItem(item)
    {
        if (item == 0 || !Object.Exists(item) || !Property.Possessed(item, "CombineType"))
        {
            if (item != 0 && Object.Exists(item))
                Object.Destroy(item);
            return false;
        }
        local ctype = Property.Get(item, "CombineType").tostring();
        local cnt = Quest.Get("CarryInv" + ctype);
        if (cnt > 0)
        {
            if (Property.Possessed(item, "StackCount"))
                Property.SetSimple(item, "StackCount", cnt);
            Quest.Set("CarryInv" + ctype, 0, 0);
            return true;
        }
        Object.Destroy(item);
        return false;
    }

    function DoLoadout()
    {
        local recip = Object.Named("Player");
        if (recip == 0)
            recip = Object.Named("Garrett");
        if (recip != 0 && Link.AnyExist("Contains", self))
        {
            local items = [];
            foreach (lnk in Link.GetAll("Contains", self))
                items.append(LinkDest(lnk));
            foreach (it in items)
            {
                Container.Remove(it, 0);
                Container.Add(it, recip, 0, 1);
                ClearItem(it);
            }
        }
        if (Object.Exists(self))
            Object.Destroy(self);
    }

    function OnDifficulty()
    {
        DoLoadout();
    }

    function OnSim()
    {
        if (message().starting)
        {
            Container.Remove(self, 0);
            DoLoadout();
        }
    }
}

class BarkLetter extends SqRootScript
{
    function OnFrobInvEnd()
    {
        SetOneShotTimer("LetterBark", 0.25);
    }

    function OnTimer()
    {
        if (message().name == "LetterBark" && Link.AnyExist("SoundDescription", self))
        {
            local snd = LinkDest(Link.GetOne("SoundDescription", self));
            if (snd != 0)
                Sound.PlayVoiceOver(self, snd);
        }
    }
}

class KarrasLetter extends BarkLetter
{
    function OnContained()
    {
        if (message().container != 0 && Object.InheritsFrom(message().container, "Avatar"))
            Quest.Set("GotLetter", message().event == 3 ? 0 : 1, 0);
    }

    function OnFrobInvEnd()
    {
        Quest.Set("GOAL_STATE_3", 1, 1);
        Quest.Set("GOAL_VISIBLE_4", 1, 0);
        base.OnFrobInvEnd();
    }

    function OnSim()
    {
        if (message().starting && Property.Possessed(self, "CombineType"))
        {
            local ctype = Property.Get(self, "CombineType").tostring();
            local carried = Quest.Get("CarryInv" + ctype);
            local player = Object.Named("Player");
            if (carried != 0 && player != 0 && Object.Exists(player))
            {
                Container.Remove(self, 0);
                Container.Add(self, player, 0, 1);
            }
        }
    }
}

class KarrasLetter12 extends KarrasLetter
{
    function OnFrobInvEnd()
    {
        Quest.Set("GOAL_STATE_4", 1, 0);
        base.OnFrobInvEnd();
    }
}

class CrazyClock extends SqRootScript
{
    function GetTimeProp()
    {
        if (!Property.Possessed(self, "ScriptTiming"))
            return 0;
        local m = Property.Get(self, "ScriptTiming").tointeger() % 720;
        return m < 0 ? m + 720 : m;
    }

    function SetTime(mins)
    {
        local wasMidnight = (GetTimeProp() == 0);
        local norm = ((mins.tointeger() % 720) + 720) % 720;
        Property.SetSimple(self, "ScriptTiming", norm);
        if (!Property.Possessed(self, "JointPos"))
            Property.Add(self, "JointPos");
        Property.Set(self, "JointPos", "Joint 4", norm * 0.5);
        Property.Set(self, "JointPos", "Joint 5", (norm % 60) * 6.0);
        local isMidnight = (norm == 0);
        if (isMidnight != wasMidnight)
            Link.BroadcastOnAllLinks(self, wasMidnight ? "TurnOff" : "TurnOn", "ControlDevice");
    }

    function ResetBaseTime()
    {
        SetData("BaseTime", GetTime());
        SetData("BaseSetting", GetTimeProp());
        SetOneShotTimer("Tock", 60.0);
    }

    function OnSim()
    {
        if (message().starting)
        {
            SetTime(GetTimeProp());
            ResetBaseTime();
        }
    }

    function OnTimer()
    {
        if (message().name != "Tock")
            return;
        if (!Locked.IsLocked(self))
        {
            local bt = IsDataSet("BaseTime") ? GetData("BaseTime").tofloat() : GetTime();
            local bs = IsDataSet("BaseSetting") ? GetData("BaseSetting").tointeger() : GetTimeProp();
            local elapsed = ((GetTime() - bt) / 60.0).tointeger();
            SetTime(bs + elapsed);
        }
        SetOneShotTimer("Tock", 60.0);
    }

    function OnNowUnlocked()
    {
        ResetBaseTime();
    }

    function OnFrobWorldEnd()
    {
        local t = GetTimeProp();
        if (Locked.IsLocked(self))
        {
            local hr = (t / 60 + 3) % 12;
            local min5 = (((t + 2) / 5) % 12 + 5) % 12;
            SetTime(hr * 60 + min5 * 5);
        }
        else
        {
            local hr = (t / 60 + 1) % 12;
            SetTime(hr * 60);
            ResetBaseTime();
        }
    }
}

class TrackHid extends SqRootScript
{
    function OnSim()
    {
        if (!message().starting)
            return;
        local qname = "Hid" + Object.GetName(self);
        if (Quest.Get(qname) != 0 && Property.Possessed(self, "DarkStat"))
        {
            local ds = Property.Get(self, "DarkStat").tointeger() & ~4;
            Property.SetSimple(self, "DarkStat", ds);
            Quest.Set("DrSScrtCnt", Quest.Get("DrSScrtCnt") - 1, 0);
        }
    }

    function OnEndScript()
    {
        if (Property.Possessed(self, "DarkStat"))
        {
            local ds = Property.Get(self, "DarkStat").tointeger();
            local qname = "Hid" + Object.GetName(self);
            if (Quest.Get(qname) == 0 && (ds & 4) == 0)
                Quest.Set(qname, 1, 1);
        }
    }
}

class AICatchPlayer extends SqRootScript
{
    function FailCatchGoal()
    {
        Quest.Set("GOAL_STATE_11", 3, 0);
    }

    function OnAIModeChange()
    {
        if (message().mode == 5)
        {
            local hp = Property.Possessed(self, "HitPoints") ? Property.Get(self, "HitPoints").tointeger() : 99;
            if (hp > 0)
                FailCatchGoal();
        }
    }

    function OnAlertness()
    {
        if (message().level == eAIScriptAlertLevel.kHighAlert)
            FailCatchGoal();
    }

    function OnHighAlert()
    {
        FailCatchGoal();
    }
}

class ConvJukebox extends SqRootScript
{
    function OnBeginScript()
    {
        Quest.SubscribeMsg(self, "LibBooks", 2);
    }

    function OnEndScript()
    {
        Quest.UnsubscribeMsg(self, "LibBooks");
    }

    function OnQuestChange()
    {
        if (message().m_pName.tolower() == "libbooks" && message().m_oldValue != message().m_newValue)
            Property.SetSimple(self, "Locked", 0);
    }

    function HandleTrigger(trigObj)
    {
        local isLocked = false;
        if (Property.Possessed(self, "Locked"))
        {
            isLocked = (Property.Get(self, "Locked").tointeger() != 0);
        }
        else
        {
            Quest.SubscribeMsg(self, "LibBooks", 2);
            Property.SetSimple(self, "Locked", 0);
        }

        if (isLocked || !Link.AnyExist("ControlDevice", self))
            return;

        local convs = [];
        foreach (lnk in Link.GetAll("ControlDevice", self))
            convs.append(LinkDest(lnk));
        if (convs.len() == 0)
            return;

        local conv = convs[Data.RandInt(1, convs.len()) - 1];
        if (conv != 0 && Object.Exists(conv))
        {
            if (Link.AnyExist("AIConversationActor", conv))
            {
                local actor = LinkDest(Link.GetOne("AIConversationActor", conv));
                if (actor != 0 && Object.Exists(actor))
                {
                    if (trigObj != 0 && Object.Exists(trigObj))
                    {
                        Object.Teleport(actor, Object.Position(trigObj), Object.Facing(trigObj));
                        Object.Destroy(trigObj);
                    }
                    if (Property.Possessed(actor, "AI_IdleOrgn"))
                        Property.Remove(actor, "AI_IdleOrgn");
                }
            }
            AI.StartConversation(conv);
            Link.DestroyMany("ControlDevice", self, conv);
        }
        Property.SetSimple(self, "Locked", 1);
    }

    function OnTurnOn() { HandleTrigger(message().from); }
}

class LibraryBook extends SqRootScript
{
    function SetAmbientOn(on)
    {
        if (Property.Possessed(self, "AmbientHacked"))
        {
            local flags = Property.Get(self, "AmbientHacked", "Flags").tointeger();
            flags = on ? (flags & ~4) : (flags | 4);
            Property.Set(self, "AmbientHacked", "Flags", flags);
        }
    }

    function ParseMask(s)
    {
        if (s == "")
            return 0;
        local i = 0;
        while (i < s.len() && (s[i] < '0' || s[i] > '9'))
            i++;
        if (i >= s.len())
            return 0;
        local numStr = "";
        while (i < s.len() && s[i] >= '0' && s[i] <= '9')
        {
            numStr += s.slice(i, i + 1);
            i++;
        }
        return numStr.tointeger();
    }

    function IsBookRead()
    {
        local qval = Quest.Get("LibBooks");
        local mask = 0;
        if (Property.Possessed(self, "TrapQVar"))
        {
            mask = ParseMask(Property.Get(self, "TrapQVar").tostring());
        }
        else if (Link.AnyExist("ControlDevice", self))
        {
            foreach (lnk in Link.GetAll("ControlDevice", self))
            {
                local dst = LinkDest(lnk);
                if (dst != 0 && Property.Possessed(dst, "TrapQVar"))
                {
                    mask = ParseMask(Property.Get(dst, "TrapQVar").tostring());
                    break;
                }
            }
        }
        return (mask & qval) != 0;
    }

    function OnBeginScript()
    {
        Quest.SubscribeMsg(self, "LibBooks", 2);
        SetAmbientOn(!IsBookRead());
    }

    function OnEndScript()
    {
        Quest.UnsubscribeMsg(self, "LibBooks");
    }

    function OnQuestChange()
    {
        if (message().m_pName.tolower() == "libbooks")
            SetAmbientOn(!IsBookRead());
    }
}

class Cultivator extends SqRootScript
{
    function OnWorldSelect()
    {
        if (Quest.Get("GOAL_STATE_3") == 0)
        {
            local vo = Object.Named("gar1308");
            local title = Data.GetString("Titles", "short_10", "", "strings");
            if (title == "Blood")
                vo = Object.Named("gar9906");
            if (vo != 0 && Object.Exists(vo))
                Sound.PlayVoiceOver(self, vo);
            Quest.Set("GOAL_STATE_3", 1, 0);
        }
    }
}

// ============================================================================
// MISSION 15: Kidnap (Cavador)
// ============================================================================

class RandPatrolPt extends SqRootScript
{
    function ParseTrap()
    {
        if (!Property.Possessed(self, "TrapQVar"))
            return null;
        local raw = Property.Get(self, "TrapQVar").tostring();
        local colon = raw.find(":");
        if (colon == null || colon < 2)
            return null;
        local qv = raw.slice(colon + 1);
        local numStr = "";
        for (local i = 0; i < colon; i++)
        {
            if (raw[i] >= '0' && raw[i] <= '9')
                numStr += raw.slice(i, i + 1);
        }
        if (numStr == "" || qv == "")
            return null;
        return { qvar = qv, val = numStr.tointeger() };
    }

    function OnBeginScript() {}

    function OnSim()
    {
        if (!message().starting)
            return;
        local p = ParseTrap();
        if (p != null && Quest.Get("CavRouteInit") == 0)
        {
            local route = -1;
            if (Engine.ConfigIsDefined("CavadorRoute"))
            {
                local ref = int_ref();
                Engine.ConfigGetInt("CavadorRoute", ref);
                local cfg = ref.tointeger();
                if (cfg >= 1 && cfg <= 3)
                    route = cfg;
            }
            if (route == -1)
                route = Data.RandInt(1, 3);
            Quest.Set(p.qvar, route, 0);
            Quest.Set("CavRouteInit", 1, 0);
        }
        SetOneShotTimer("Go", 0.01);
    }

    function OnTimer()
    {
        if (message().name != "Go")
            return;
        local p = ParseTrap();
        if (p != null)
        {
            local cur = Quest.Get(p.qvar);
            if (cur != 0 && cur != p.val)
                Object.Destroy(self);
        }
    }
}

class BlueLightSensor extends SqRootScript
{
    function Check()
    {
        if (Link.AnyExist("ScriptParams", self))
        {
            local lnk = Link.GetOne("ScriptParams", self);
            local thresh = LinkTools.LinkGetData(lnk, "").tofloat();
            local target = LinkDest(lnk);
            if (target != 0 && Object.Exists(target))
            {
                local inRange = ((Object.Position(self) - Object.Position(target)).Length() < thresh);
                local last = IsDataSet("Last") ? (GetData("Last").tointeger() != 0) : !inRange;
                if (inRange != last)
                {
                    if (inRange)
                    {
                        if (IsDataSet("OffTimer"))
                        {
                            KillTimer(GetData("OffTimer"));
                            ClearData("OffTimer");
                        }
                        Link.BroadcastOnAllLinks(self, "TurnOn", "ControlDevice");
                    }
                    else if (!Locked.IsLocked(self))
                    {
                        local delayMs = Property.Possessed(self, "ScriptTiming") ? Property.Get(self, "ScriptTiming").tointeger() : 240000;
                        local h = SetOneShotTimer("Off", delayMs.tofloat() / 1000.0);
                        SetData("OffTimer", h);
                    }
                }
                SetData("Last", inRange ? 1 : 0);
            }
        }
        SetOneShotTimer("Check", 5.0);
    }

    function OnSim()
    {
        if (message().starting)
            Check();
    }

    function OnTimer()
    {
        local nm = message().name;
        if (nm == "Check")
            Check();
        else if (nm == "Off")
            Link.BroadcastOnAllLinks(self, "TurnOff", "ControlDevice");
    }
}

class MrCavador extends SqRootScript
{
    function OnSlain()
    {
        Quest.Set("GOAL_STATE_1", 3, 0);
    }

    function OnKnockout()
    {
        local watches = [];
        foreach (lnk in Link.GetAll("~AIWatchObj", self))
            watches.append(lnk);
        foreach (lnk in watches)
            Link.Destroy(lnk);
    }

    function OnAIModeChange()
    {
        if (message().mode == 5 && message().previous_mode != 5)
            OnKnockout();
    }
}
