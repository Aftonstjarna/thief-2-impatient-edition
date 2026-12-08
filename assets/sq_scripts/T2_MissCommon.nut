// Shared & Cross-Mission Thief II Scripts (M1, M2, M4, M7, M9, M12)
// Native-first parity implementations for Thief1Remastered Engine 4.9

// ----------------------------------------------------------------------------
// SpecialGoals: Dispatched between Mission 4 (casualty limits) and
// Mission 12 (carryover inventory to Mission 13 via CarryInv<CombineType>)
// ----------------------------------------------------------------------------
class SpecialGoals extends SqRootScript
{
    function IsM4()
    {
        return Quest.Exists("casualty_limit_0");
    }

    function CheckCasualties()
    {
        local ko = Quest.Exists("DrSKnockout") ? Quest.Get("DrSKnockout") : 0;
        local kills = IsDataSet("Kills") ? GetData("Kills").tointeger() : 0;
        local total = ko + kills;
        for (local i = 0; i < 3; i++)
        {
            local limName = "casualty_limit_" + i;
            if (!Quest.Exists(limName))
                continue;
            local gName = "goal_state_" + (i + 1);
            if (total > Quest.Get(limName) && Quest.Get(gName) != 3)
                Quest.Set(gName, 3, 0);
        }
    }

    function OnBeginScript()
    {
        if (IsM4())
        {
            Quest.SubscribeMsg(self, "DrSKnockout", 2);
            if (!IsDataSet("Kills"))
                SetData("Kills", 0);
        }
    }

    function OnQuestChange()
    {
        if (IsM4() && message().m_pName.tolower() == "drsknockout")
            CheckCasualties();
    }

    function OnMessage()
    {
        if (IsM4() && message().message.tolower() == "j'accuse")
        {
            local culprit = message().from;
            if (culprit != 0 && Object.Exists(culprit) && !Object.HasMetaProperty(culprit, "M-WasKnockedOut"))
            {
                local k = IsDataSet("Kills") ? GetData("Kills").tointeger() : 0;
                SetData("Kills", k + 1);
                CheckCasualties();
            }
        }
    }

    function SaveCarryItem(obj)
    {
        if (obj == 0 || !Object.Exists(obj) || !Property.Possessed(obj, "CombineType"))
            return;
        local ctype = Property.Get(obj, "CombineType").tostring();
        if (ctype == "")
            return;
        local cnt = Property.Possessed(obj, "StackCount") ? Property.Get(obj, "StackCount").tointeger() : 1;
        if (cnt != 0)
            Quest.Set("CarryInv" + ctype, cnt, 1);
    }

    function OnSim()
    {
        if (!IsM4() && !message().starting)
        {
            foreach (lnk in Link.GetAll("Contains", self))
                SaveCarryItem(LinkDest(lnk));
        }
    }
}

// ----------------------------------------------------------------------------
// TheRecording (M7 Obj 149 & M9 Obj 1610): Ambient wax cylinder playback
// ----------------------------------------------------------------------------
class TheRecording extends SqRootScript
{
    function OnSim()
    {
        if (message().starting)
            SetData("Playing", 0);
    }

    function OnFrobInvEnd()
    {
        local aborted = false;
        try { aborted = message().Abort; } catch (e) {}
        if (!aborted && (!IsDataSet("Playing") || GetData("Playing").tointeger() == 0))
        {
            if (Link.AnyExist("SoundDescription", self))
            {
                local schema = LinkDest(Link.GetOne("SoundDescription", self));
                if (schema != 0 && Sound.PlaySchemaAmbient(self, schema, 0))
                    SetData("Playing", 1);
            }
        }
    }

    function OnSchemaDone()
    {
        local snd = Object.Named(message().name);
        if (snd != 0 && Link.AnyExist("SoundDescription", self, snd))
            SetData("Playing", 0);
    }
}

// ----------------------------------------------------------------------------
// PromptOnTrig & ScoreLesson (M1 & M2 Training Prompt Triggers)
// ----------------------------------------------------------------------------
class PromptOnTrig extends SqRootScript
{
    function SendPrompt()
    {
        local p = Object.Named("Player");
        if (p != 0 && Object.Exists(p))
            PostMessage(p, "Prompt");
    }

    function OnTurnOn() { SendPrompt(); }
    function OnTurnOff() { SendPrompt(); }
    function OnMessage() { SendPrompt(); }
}

class ScoreLesson extends PromptOnTrig
{
    function OnTurnOn()
    {
        if (Property.Possessed(self, "TrapQVar"))
        {
            local qv = Property.Get(self, "TrapQVar").tostring();
            if (qv != "")
                Quest.Set(qv, 1, 1);
        }
        base.OnTurnOn();
    }

    function OnMessage()
    {
        if (message().message == "TurnOn" && Property.Possessed(self, "TrapQVar"))
        {
            local qv = Property.Get(self, "TrapQVar").tostring();
            if (qv != "")
                Quest.Set(qv, 1, 1);
        }
        base.OnMessage();
    }
}

// ----------------------------------------------------------------------------
// Training Helpers & System (M1 & M2 Normal-difficulty Interactive Prompts)
// ----------------------------------------------------------------------------
class TrackWorldObj extends SqRootScript
{
    function ResetID()
    {
        if (Quest.Get("WorldID") == self)
            Quest.Set("WorldID", 0, 0);
    }

    function OnWorldSelect() { Quest.Set("WorldID", self, 0); }
    function OnWorldDeSelect() { Quest.Set("WorldID", 0, 0); }
    function OnDestroy() { ResetID(); }

    function OnContained()
    {
        if (message().event != 3)
            ResetID();
    }
}

class TrackInv extends SqRootScript
{
    function InvType()
    {
        return Property.Possessed(self, "InvType") ? Property.Get(self, "InvType").tointeger() : 0;
    }

    function SetUI(val)
    {
        Quest.Set(InvType() == 2 ? "WeapUI" : "InvUI", val, 0);
    }

    function SetID(obj)
    {
        Quest.Set(InvType() == 2 ? "WeapID" : "InvID", obj, 0);
    }

    function OnFrobInvBegin()
    {
        if (message().Abort != 0)
            SetUI(1);
        else if (InvType() == 2)
            SetUI(2);
        if (Object.InheritsFrom(self, "Flare"))
            Quest.Set("tr_UseFlareLight", 1, 1);
    }

    function OnFrobInvEnd() { SetUI(1); }
    function OnFrobToolEnd() { SetUI(1); }

    function OnFrobToolBegin()
    {
        // M2 only (M1 has CoshTarget)
        if (!Object.Exists(Object.Named("CoshTarget")))
            SetUI(2);
    }

    function OnInvSelect() { SetID(self); SetUI(1); }
    function OnInvFocus() { SetID(self); SetUI(1); }
    function OnInvDeSelect() { SetUI(0); SetID(0); }
    function OnInvDeFocus() { SetUI(0); SetID(0); }
    function OnDestroy() { SetUI(0); SetID(0); }

    function OnSlain()
    {
        if (Object.InheritsFrom(self, "FlashBomb") && Link.AnyExist("~Firer", self))
        {
            Quest.Set("tr_DropOrUseFlashBomb", 1, 1);
            Quest.Set("tr_DropFlashBomb", 1, 1);
        }
    }
}

class TrackDoor extends SqRootScript
{
    function Prompt()
    {
        if (self == Quest.Get("WorldID"))
        {
            local p = Object.Named("Player");
            if (p != 0)
                PostMessage(p, "Prompt");
        }
    }

    function OnDoorHalt() { Prompt(); }
    function OnDoorOpen() { Prompt(); }
    function OnDoorClose() { Prompt(); }
    function OnDoorClosing() { Prompt(); }
    function OnNowLocked() { Prompt(); }

    function OnDoorOpening()
    {
        local basso = Object.Named("Basso");
        if (basso != 0 && Link.AnyExist("AIDoor", basso, self))
            LinkTools.LinkSetData(Link.GetOne("AIDoor", basso, self), "", 0);
        Prompt();
    }

    function OnNowUnlocked()
    {
        // M2 lockpicking tutorial completion
        if (!Object.Exists(Object.Named("CoshTarget")))
        {
            local world = Quest.Get("WorldID");
            local inv = Quest.Get("InvID");
            local invUI = Quest.Get("InvUI");
            if (inv != 0 && world == self && Object.InheritsFrom(inv, "Lockpick") && invUI == 2 &&
                Property.Possessed(self, "PickCfg") && !Link.AnyExist("~AIDoor", self))
            {
                if (Object.InheritsFrom(self, "Door"))
                {
                    Quest.Set("tr_LockpickDoor", 1, 1);
                    Quest.Set("tr_SelectPickDoor", 1, 1);
                }
                else if (Object.InheritsFrom(self, "Container"))
                {
                    Quest.Set("tr_LockpickChest", 1, 1);
                    Quest.Set("tr_SelectPickChest", 1, 1);
                }
                else if (Object.InheritsFrom(self, "Lockbox"))
                {
                    Quest.Set("tr_LockpickBox", 1, 1);
                    Quest.Set("tr_SelectPickBox", 1, 1);
                }
            }
        }
        Prompt();
    }

    function OnFrobWorldEnd()
    {
        if (Object.InheritsFrom(self, "Door") && !Locked.IsLocked(self) && Object.InheritsFrom(message().Frobber, "Avatar"))
        {
            local st = Door.GetDoorState(self);
            if (st == 1 || st == 3)
                Quest.Set("tr_UseDoorClose", 1, 1);
            else
                Quest.Set("tr_UseDoorOpen", 1, 1);
        }
    }
}

class Training extends SqRootScript
{
    function IsM1()
    {
        return Object.Exists(Object.Named("CoshTarget"));
    }

    function IsTool(obj)
    {
        return obj != 0 && Object.Exists(obj) && Property.Possessed(obj, "FrobInfo") &&
            Property.Get(obj, "FrobInfo", "Tool Action").tointeger() != 0;
    }

    function HasItemType(container, arch)
    {
        foreach (lnk in Link.GetAll("Contains", container))
        {
            if (Object.InheritsFrom(LinkDest(lnk), arch))
                return true;
        }
        return false;
    }

    function IsDoor(obj)
    {
        return obj != 0 && (Property.Possessed(obj, "RotDoor") || Property.Possessed(obj, "TransDoor"));
    }

    function LessonDone(name)
    {
        return Quest.Get("difficulty") > 0 || Quest.Get("tr_" + name) != 0;
    }

    function Score(name)
    {
        Quest.Set("tr_" + name, 1, 1);
        UpdatePrompt();
    }

    function AppendKeyLine(lines, act)
    {
        if (act == "")
            return lines;
        local cmd = Data.GetString("PlayCmd", act + "_command", "", "strings");
        if (cmd != "" && DarkUI.IsCommandBound(cmd))
        {
            local label = Data.GetString("PlayAct", act, "", "strings");
            local bind = DarkUI.DescribeKeyBinding(cmd);
            local sep = (lines == "") ? "" : "\n";
            return lines + sep + label + " = " + bind;
        }
        return lines;
    }

    function ShowLesson(hintName, act1, act2, act3)
    {
        if (LessonDone(hintName))
            return false;
        local hint = Data.GetString("PlayHint", hintName, "", "strings");
        local binds = "";
        binds = AppendKeyLine(binds, act1);
        binds = AppendKeyLine(binds, act2);
        binds = AppendKeyLine(binds, act3);
        local text = (binds == "") ? hint : (hint == "" ? binds : (hint + "\n" + binds));
        DarkUI.TextMessage(text, 30000);
        SetData("LessonTime", GetTime());
        return true;
    }

    function SetTip(tip)
    {
        SetData("Tip", tip);
    }

    function ShowTip()
    {
        local tip = IsDataSet("Tip") ? GetData("Tip").tointeger() : 0;
        if (tip == 1 && IsM1())
        {
            if (!ShowLesson("CheckMap", "Map", "", ""))
                return false;
        }
        else if (tip == 2 && IsM1())
        {
            if (!ShowLesson("VisGem", "", "", ""))
                return false;
        }
        else if (tip == 3)
        {
            DarkUI.TextMessage(Data.GetString("PlayHint", "NewGoal", "", "strings"), 5000);
            SetOneShotTimer("TipClear", 5.0);
        }
        else if (tip == 4)
        {
            DarkUI.TextMessage(Data.GetString("PlayHint", "DoneGoal", "", "strings"), 5000);
            SetOneShotTimer("TipClear", 5.0);
        }
        else
        {
            return false;
        }
        SetData("TipLock", 1);
        SetOneShotTimer("TipUnlock", 5.0);
        return true;
    }

    function IsPortable(obj)
    {
        if (obj == 0 || !Object.Exists(obj) || !Property.Possessed(obj, "FrobInfo"))
            return false;
        if ((Property.Get(obj, "FrobInfo", "World Action").tointeger() & 1) == 0)
            return false;
        if (Link.AnyExist("~Contains", obj))
        {
            local holder = LinkDest(Link.GetOne("~Contains", obj));
            if (holder != 0 && Property.Possessed(holder, "AI"))
            {
                if (Link.AnyExist("AIAwareness", holder, self))
                {
                    local aw = Link.GetOne("AIAwareness", holder, self);
                    if (LinkTools.LinkGetData(aw, "Level").tointeger() != 0)
                        return false;
                }
            }
        }
        return true;
    }

    function FindKeyMatchInArch(arch, target)
    {
        if (arch == 0 || !Object.Exists(arch))
            return false;
        if (Property.Possessed(arch, "KeySrc") && Key.TryToUseKey(arch, target, 3))
            return true;
        foreach (lnk in Link.GetAll("~MetaProp", arch))
        {
            if (FindKeyMatchInArch(LinkDest(lnk), target))
                return true;
        }
        return false;
    }

    function KeyExistsFor(archName, target)
    {
        local arch = Object.Named(archName);
        return FindKeyMatchInArch(arch, target);
    }

    function FindPlayerKeyFor(target)
    {
        foreach (lnk in Link.GetAll("Contains", self))
        {
            local item = LinkDest(lnk);
            if (Property.Possessed(item, "KeySrc") && Key.TryToUseKey(item, target, 3))
                return true;
        }
        return false;
    }

    function InRoom(roomObj)
    {
        return roomObj != 0 && Link.AnyExist("~Population", self, roomObj);
    }

    function CheckPotion(inv, world, weap)
    {
        if (world == 0 && inv != 0 && Object.InheritsFrom(inv, "HealingPotion"))
        {
            local hp = Property.Possessed(self, "HitPoints") ? Property.Get(self, "HitPoints").tointeger() : 0;
            local mx = Property.Possessed(self, "MAX_HP") ? Property.Get(self, "MAX_HP").tointeger() : 0;
            if (hp < mx)
                return ShowLesson("UsePotionHeal", "Use", "", "");
        }
        return false;
    }

    function CheckFlashBomb(inv, world, weap)
    {
        if (inv != 0 && Object.InheritsFrom(inv, "FlashBomb"))
        {
            if (world != 0)
                return ShowLesson("DropFlashBomb", "Drop", "", "");
            return ShowLesson("DropOrUseFlashBomb", "Drop", "Use", "");
        }
        return false;
    }

    function CheckFlare(inv, world, weap)
    {
        if (inv != 0 && Object.InheritsFrom(inv, "LitFlare"))
        {
            if (world != 0)
                return ShowLesson("DropFlare", "Drop", "", "");
            return ShowLesson("DropOrUseFlare", "Drop", "Use", "");
        }
        if (inv != 0 && Object.InheritsFrom(inv, "Flare") && world == 0)
            return ShowLesson("UseFlareLight", "Use", "", "");
        return false;
    }

    function CheckBlackjack(inv, world, weap)
    {
        local target = Object.Named("CoshTarget");
        if (LessonDone("SelectBlackjack") || target == 0 || !InRoom(Object.Named("CoshPromptRoom")))
            return false;
        if (Property.Possessed(target, "AI_Mode") && Property.Get(target, "AI_Mode").tointeger() == 5)
            return false;

        local pPos = Object.Position(self);
        local tPos = Object.Position(target);
        local dx = tPos.x - pPos.x;
        local dy = tPos.y - pPos.y;
        local deg = atan2(dy, dx) * 180.0 / 3.14159265;
        local rel = ((deg - Object.Facing(target).z) % 360.0 + 360.0) % 360.0;
        if (rel > 45.0 && rel < 315.0)
            return false;

        local shown = false;
        if (weap != 0 && Object.InheritsFrom(weap, "Blackjack"))
        {
            local wui = Quest.Get("WeapUI");
            if (wui == 1)
                shown = ShowLesson("PullBackArm", "Attack", "", "");
            else if (wui == 2)
            {
                local dist = (tPos - pPos).Length();
                local aimDiff = ((deg - Object.Facing(self).z) % 360.0 + 360.0) % 360.0;
                if (dist > 4.5)
                    shown = ShowLesson("ReleaseArm", "Attack", "", "");
                else if (aimDiff < 10.0 || aimDiff > 350.0)
                    shown = ShowLesson("ReleaseArmClose", "Attack", "", "");
                else
                    shown = ShowLesson("ReleaseArm", "Attack", "", "");
            }
        }
        else
        {
            shown = ShowLesson("SelectBlackjack", "ReadyBlackjack", "", "");
        }

        if (shown)
        {
            SetOneShotTimer("Update", 0.25);
            local vo = Object.Named("gar0108");
            if (vo != 0)
                Sound.PlayVoiceOver(self, vo);
        }
        return shown;
    }

    function CheckWaterArrow(inv, world, weap)
    {
        if (LessonDone("SelectWaterArrow") || !InRoom(Object.Named("TorchTrig")))
            return false;
        if (weap != 0 && Object.InheritsFrom(weap, "water"))
        {
            local wui = Quest.Get("WeapUI");
            if (wui == 1)
                return ShowLesson("PullArrow", "Attack", "", "");
            if (wui == 2)
                return ShowLesson("ReleaseArrow", "Attack", "", "");
            return false;
        }
        if (HasItemType(self, "water"))
        {
            if (ShowLesson("SelectWaterArrow", "ReadyWater", "", ""))
            {
                local vo = Object.Named("gar0106");
                if (vo != 0)
                    Sound.PlayVoiceOver(self, vo);
                return true;
            }
        }
        return false;
    }

    function CheckDoorM1(inv, world, weap)
    {
        if (!IsDoor(world))
            return false;
        if (Locked.IsLocked(world))
        {
            if (inv != 0 && Property.Possessed(inv, "KeySrc") && Key.TryToUseKey(inv, world, 3))
                return ShowLesson("UseKeyUnlock", "Use", "", "");
            if (FindPlayerKeyFor(world))
                return ShowLesson("SelectKey", "CycleInventory", "Countercycle", "");
            if (KeyExistsFor("Key", world) && world != Object.Named("JenivereDoor"))
                return ShowLesson("GoFindKey", "", "", "");
            return ShowLesson("NoKeyDoor", "", "", "");
        }
        if (IsTool(inv))
        {
            if (Property.Possessed(inv, "KeySrc") && Key.TryToUseKey(inv, world, 3))
                return ShowLesson("UseKeyLock", "Use", "", "");
            return ShowLesson("SelectNonTool", "Use", "CycleInventory", "Countercycle");
        }
        local st = Door.GetDoorState(world);
        if (st == 1 || st == 3)
            return ShowLesson("UseDoorClose", "Use", "", "");
        return ShowLesson("UseDoorOpen", "Use", "", "");
    }

    function CheckPickpocket(inv, world, weap)
    {
        if (!IsPortable(world))
            return false;
        if (Link.AnyExist("~Contains", world))
        {
            local holder = LinkDest(Link.GetOne("~Contains", world));
            if (holder != 0 && Object.InheritsFrom(holder, "Creature"))
                return ShowLesson("UsePickpocket", "Use", "", "");
        }
        return false;
    }

    function CheckTakeKey(inv, world, weap)
    {
        return IsPortable(world) && Object.InheritsFrom(world, "Key") && ShowLesson("UseKeyTake", "Use", "", "");
    }

    function CheckTakeLoot(inv, world, weap)
    {
        return IsPortable(world) && Property.Possessed(world, "Loot") && ShowLesson("UseLootTake", "Use", "", "");
    }

    function CheckTakePortable(inv, world, weap)
    {
        return IsPortable(world) && ShowLesson("UsePortable", "Use", "", "");
    }

    function CheckMantle(inv, world, weap)
    {
        local mtrig = Object.Named("MantleTrig");
        if (mtrig == 0)
            return false;
        foreach (lnk in Link.GetAll("~Population", self))
        {
            local rm = LinkDest(lnk);
            if (Link.AnyExist("ControlDevice", rm, mtrig))
                return ShowLesson("JumpMantle", "Jump", "", "");
        }
        return false;
    }

    function CheckDoorM2(inv, world, weap)
    {
        if (!IsDoor(world))
            return false;
        if (Locked.IsLocked(world) && Door.GetDoorState(world) == 0)
        {
            if (inv != 0 && Property.Possessed(inv, "KeySrc") && Key.TryToUseKey(inv, world, 3))
                return ShowLesson("UseKeyUnlock", "Use", "", "");
            if (FindPlayerKeyFor(world))
                return ShowLesson("SelectKey", "CycleInventory", "Countercycle", "");
            if (Property.Possessed(world, "PickCfg"))
            {
                if (inv != 0 && Object.InheritsFrom(inv, "Lockpick"))
                    ShowLesson("LockpickDoor", "Use", "", "");
                else
                    ShowLesson("SelectPickDoor", "CycleInventory", "Countercycle", "");
                return true;
            }
            if (KeyExistsFor("Key", world))
                return ShowLesson("GoFindKey", "", "", "");
            foreach (lnk in Link.GetAll("Lock", world))
            {
                local lb = LinkDest(lnk);
                if (Object.InheritsFrom(lb, "Lockbox") && Locked.IsLocked(lb))
                    return ShowLesson("LockBoxLock", "", "", "");
            }
            if (Link.AnyExist("~ControlDevice", world))
                return ShowLesson("LockControl", "", "", "");
            return false;
        }
        if (IsTool(inv))
        {
            if (Property.Possessed(inv, "KeySrc") && Key.TryToUseKey(inv, world, 3))
                return ShowLesson("UseKeyLock", "Use", "", "");
            return false;
        }
        local st = Door.GetDoorState(world);
        if (st == 1 || st == 3)
            return ShowLesson("UseDoorClose", "Use", "", "");
        return ShowLesson("UseDoorOpen", "Use", "", "");
    }

    function CheckChest(inv, world, weap)
    {
        if (world != 0 && Object.InheritsFrom(world, "Container") && Locked.IsLocked(world) && Property.Possessed(world, "PickCfg"))
        {
            if (inv != 0 && Object.InheritsFrom(inv, "Lockpick"))
                return ShowLesson("LockpickChest", "Use", "", "");
            return ShowLesson("SelectPickChest", "CycleInventory", "Countercycle", "");
        }
        return false;
    }

    function CheckLockbox(inv, world, weap)
    {
        if (world != 0 && Object.InheritsFrom(world, "Lockbox") && Locked.IsLocked(world))
        {
            if (Property.Possessed(world, "PickCfg"))
            {
                if (inv != 0 && Object.InheritsFrom(inv, "Lockpick"))
                    return ShowLesson("LockpickBox", "Use", "", "");
                return ShowLesson("SelectPickBox", "CycleInventory", "Countercycle", "");
            }
            if (inv != 0 && Property.Possessed(inv, "KeySrc") && Key.TryToUseKey(inv, world, 3))
                return ShowLesson("UseKeyUnlock", "Use", "", "");
            if (FindPlayerKeyFor(world))
                return ShowLesson("SelectKey", "CycleInventory", "Countercycle", "");
            if (KeyExistsFor("Key", world))
                return ShowLesson("GoFindKeyBox", "", "", "");
        }
        return false;
    }

    function CheckSwitch(inv, world, weap)
    {
        if (world != 0 && Property.Possessed(world, "FrobInfo") && (Property.Get(world, "FrobInfo", "World Action").tointeger() & 0x02) != 0)
        {
            if (Object.InheritsFrom(world, "Buttons"))
                return ShowLesson("UseButton", "Use", "", "");
            if (Object.InheritsFrom(world, "Levers"))
                return ShowLesson("UseLever", "Use", "", "");
        }
        return false;
    }

    function RunLessons(inv, world, weap)
    {
        if (IsM1())
        {
            return CheckPotion(inv, world, weap) ||
                CheckBlackjack(inv, world, weap) ||
                CheckWaterArrow(inv, world, weap) ||
                CheckDoorM1(inv, world, weap) ||
                CheckFlashBomb(inv, world, weap) ||
                CheckPickpocket(inv, world, weap) ||
                CheckTakeKey(inv, world, weap) ||
                CheckTakeLoot(inv, world, weap) ||
                CheckTakePortable(inv, world, weap) ||
                CheckFlare(inv, world, weap);
        }
        return CheckPotion(inv, world, weap) ||
            CheckMantle(inv, world, weap) ||
            CheckDoorM2(inv, world, weap) ||
            CheckChest(inv, world, weap) ||
            CheckLockbox(inv, world, weap) ||
            CheckSwitch(inv, world, weap) ||
            CheckFlashBomb(inv, world, weap) ||
            CheckFlare(inv, world, weap);
    }

    function UpdatePrompt()
    {
        local inv = Quest.Get("InvID");
        local weap = Quest.Get("WeapID");
        local world = Quest.Get("WorldID");
        if (world != 0 && Link.AnyExist("Contains", self, world))
            world = 0;

        if (IsDataSet("TipLock") && ShowTip())
            return;

        if (Quest.Get("difficulty") <= 0 && RunLessons(inv, world, weap))
        {
            SetTip(0);
            return;
        }

        if (ShowTip())
            return;

        local lTime = IsDataSet("LessonTime") ? GetData("LessonTime").tofloat() : 0.0;
        if (GetTime() - lTime > 1.0)
            DarkUI.TextMessage("", 30000);
        else
            SetOneShotTimer("Update", 0.5);
    }

    function OnBeginScript()
    {
        if (!Object.InheritsFrom(self, "Avatar") || Quest.Get("difficulty") != 0)
            return;

        if (!IsDataSet("Init"))
        {
            SetData("Init", 1);
            local qvars = ["WeapID", "InvID", "WorldID", "WeapUI"];
            foreach (qv in qvars)
            {
                Quest.Set(qv, Quest.Exists(qv) ? Quest.Get(qv) : 0, 0);
                Quest.SubscribeMsg(self, qv, 2);
            }
            SetData("LessonTime", 0.0);
            SetOneShotTimer("Prompt", 25.0);
        }
    }

    function OnSim()
    {
        if (!message().starting || !Object.InheritsFrom(self, "Avatar") || Quest.Get("difficulty") != 0)
            return;
        if (IsDataSet("TaggedObjs"))
            return;
        SetData("TaggedObjs", 1);

        local maxObj = 2048;
        if (Engine.ConfigIsDefined("obj_max"))
        {
            local ref = int_ref();
            Engine.ConfigGetInt("obj_max", ref);
            if (ref.tointeger() > 0)
                maxObj = ref.tointeger();
        }

        local mpDoor = Object.Named("M1_TrackDoor");
        local mpWorld = Object.Named("M1_TrackWorld");
        local mpInv = Object.Named("M1_TrackInv");
        local isM1 = IsM1();

        for (local obj = 1; obj <= maxObj; obj++)
        {
            if (obj == self || !Object.Exists(obj) || !Property.Possessed(obj, "FrobInfo"))
                continue;
            local wAct = Property.Get(obj, "FrobInfo", "World Action").tointeger();
            if (wAct == 0)
                continue;
            if ((wAct & 0x10) == 0)
                Property.Set(obj, "FrobInfo", "World Action", wAct | 0x10);
            if (IsDoor(obj) || (!isM1 && Property.Possessed(obj, "PickCfg")))
            {
                if (mpDoor != 0 && !Object.HasMetaProperty(obj, mpDoor))
                    Object.AddMetaProperty(obj, mpDoor);
            }
            else
            {
                if (mpWorld != 0 && !Object.HasMetaProperty(obj, mpWorld))
                    Object.AddMetaProperty(obj, mpWorld);
                if ((wAct & 0x01) != 0 && mpInv != 0 && !Object.HasMetaProperty(obj, mpInv))
                    Object.AddMetaProperty(obj, mpInv);
            }
        }
    }

    function OnQuestChange() { UpdatePrompt(); }

    function OnDamage()
    {
        if (message().damage < 0 && Object.InheritsFrom(message().culprit, "HealingPotion"))
            Score("UsePotionHeal");
        else
            UpdatePrompt();
    }

    function OnContainer()
    {
        if (Quest.Get("difficulty") != 0)
            return;
        local item = message().containee;
        local ev = message().event;
        if (ev == 2 || ev == 4)
        {
            local mpInv = Object.Named("M1_TrackInv");
            if (mpInv != 0 && item != 0 && !Object.HasMetaProperty(item, mpInv))
                Object.AddMetaProperty(item, mpInv);
            if (item != 0 && (!Property.Possessed(item, "InvType") || Property.Get(item, "InvType").tointeger() == 0))
            {
                Quest.Set("InvID", 0, 0);
                Quest.Set("InvUI", 0, 0);
            }
            if (IsM1() && GetTime() > 0.0 && item != 0)
            {
                if (Property.Possessed(item, "Loot"))
                    Score(LessonDone("UseLootTake") ? "UsePortable" : "UseLootTake");
                else if (Object.InheritsFrom(item, "Key"))
                    Score(LessonDone("UseLootTake") ? "UsePortable" : "UseKeyTake");
                else
                    Score("UsePortable");
                return;
            }
        }
        else if (item != 0 && Object.InheritsFrom(item, "LitFlare"))
        {
            Score("DropOrUseFlare");
            return;
        }
        UpdatePrompt();
    }

    function OnTimer()
    {
        local nm = message().name;
        if (nm == "Prompt")
        {
            UpdatePrompt();
            SetOneShotTimer("Prompt", 25.0);
        }
        else if (nm == "Update")
        {
            UpdatePrompt();
        }
        else if (nm == "TipUnlock")
        {
            ClearData("TipLock");
            UpdatePrompt();
        }
        else if (nm == "TipClear")
        {
            SetTip(0);
            UpdatePrompt();
        }
    }

    function OnCheckMap()
    {
        if (IsM1())
            SetTip(1);
        UpdatePrompt();
    }

    function OnVisGem()
    {
        if (IsM1())
            SetTip(2);
        UpdatePrompt();
    }

    function OnPopup()
    {
        local d = "";
        try { d = message().data.tostring(); } catch (e) {}
        if (d == "NewGoal")
            SetTip(3);
        else if (d == "DoneGoal")
            SetTip(4);
        UpdatePrompt();
    }

    function OnPrompt() { UpdatePrompt(); }

    function OnMessage()
    {
        local m = message().message;
        if (m == "CheckMap" && IsM1())
            SetTip(1);
        else if (m == "VisGem" && IsM1())
            SetTip(2);
        else if (m == "Popup")
        {
            local d = "";
            try { d = message().data.tostring(); } catch (e) {}
            if (d == "NewGoal")
                SetTip(3);
            else if (d == "DoneGoal")
                SetTip(4);
        }
        UpdatePrompt();
    }
}
