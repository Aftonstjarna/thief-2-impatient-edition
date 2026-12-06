// Missions 1, 4, and 6 Mission-Specific Scripts for Thief II (Thief1Remastered Engine 4.9)

// ============================================================================
// MISSION 1: Running Interference
// ============================================================================

class ExtractionZone extends SqRootScript
{
    function Update(who, entering)
    {
        local gs = Quest.Get("goal_state_1");
        if (gs == 2 || gs == 3)
            return;

        local val = entering ? 1 : 0;
        if (who == Object.Named("Basso"))
            Quest.Set("BassoOK", val, 0);
        else if (who == Object.Named("Jenivere"))
            Quest.Set("JenOK", val, 0);
        else if (who == Object.Named("Player"))
            Quest.Set("PlayerOK", val, 0);

        local done = (Quest.Get("PlayerOK") != 0 && Quest.Get("BassoOK") != 0 && Quest.Get("JenOK") != 0) ? 1 : 0;
        Quest.Set("goal_state_1", done, 0);
    }

    function OnPlayerRoomEnter() { Update(message().MoveObjId, true); }
    function OnCreatureRoomEnter() { Update(message().MoveObjId, true); }
    function OnPlayerRoomExit() { Update(message().MoveObjId, false); }
    function OnCreatureRoomExit() { Update(message().MoveObjId, false); }
}

class AwakeToEscape extends SqRootScript
{
    function OnAIModeChange()
    {
        if (message().mode == 5)
            Quest.Set("goal_state_1", 3, 0);
    }
}

class Jenivere extends SqRootScript
{
    function OnMessage()
    {
        local m = message().message.tolower();
        if (m == "followbasso")
        {
            local basso = Object.Named("Basso");
            if (basso != 0)
            {
                local mp = 0;
                for (local i = 0; i <= 665; i++)
                {
                    local cand = Object.Named("M-Follow" + i);
                    if (cand == 0)
                        break;
                    mp = cand;
                }
                if (mp != 0)
                    Object.AddMetaProperty(basso, mp);
                Link.Create("AIWatchObj", self, basso);
                if (mp != 0)
                    Object.RemoveMetaProperty(basso, mp);
            }
            Reply(1);
        }
        else if (m == "seebasso")
        {
            if (Link.AnyExist("~AIConversationActor", self))
                AI.StartConversation(LinkDest(Link.GetOne("~AIConversationActor", self)));
        }
    }
}

class Basso extends SqRootScript
{
    function SetNextThought(delay)
    {
        Property.Set(self, "AI_IdleOrgn", "Original Location", Object.Position(self));
        if (IsDataSet("ThinkTimer"))
        {
            KillTimer(GetData("ThinkTimer"));
            ClearData("ThinkTimer");
        }
        SetData("ThinkTimer", SetOneShotTimer("Think", delay.tofloat(), delay.tofloat()));
    }

    function GoNext()
    {
        if (Link.AnyExist("Route", self))
        {
            local marker = LinkDest(Link.GetOne("Route", self));
            if (marker != 0 && Object.Exists(marker))
            {
                if (!Link.AnyExist("AIWatchObj", self, marker))
                    Link.Create("AIWatchObj", self, marker);
                if (Property.Possessed(marker, "AI_SigRsp"))
                    Property.CopyFrom(self, "AI_SigRsp", marker);
                SetNextThought(5.0);
                AI.Signal(self, "GoTo");
            }
        }
    }

    function OnSim()
    {
        if (message().starting)
        {
            Sound.PreLoad("bas0101a");
            SetNextThought(11.0);
        }
    }

    function OnDamage()
    {
        SetNextThought(5.0);
    }

    function OnMessage()
    {
        local m = message().message.tolower();
        if (m == "goto")
        {
            GoNext();
        }
        else if (m == "startpicking")
        {
            Link.DestroyMany("Route", self, 0);
            local mp = Object.Named("M-DoesPatrol");
            if (mp != 0 && Object.HasMetaProperty(self, mp))
                Object.RemoveMetaProperty(self, mp);
            Link.DestroyMany("AICurrentPatrol", self, 0);
            SetNextThought(11.0);
        }
        else if (m == "doorpickspoof")
        {
            local jendoor = Object.Named("JenivereDoor");
            local snd = Object.Named("lockpik");
            if (jendoor != 0 && snd != 0)
                Sound.PlaySchemaAtObject(jendoor, snd, jendoor, 0);
            if (jendoor != 0)
                ActReact.React("tweq_control", 1.0, jendoor, 0, eTweqType.kTweqTypeJoints, eTweqDo.kTweqDoActivate);
        }
        else if (m == "finishpicking")
        {
            local jendoor = Object.Named("JenivereDoor");
            if (jendoor != 0)
            {
                Sound.HaltSchema(jendoor, "", 0);
                ActReact.React("tweq_control", 1.0, jendoor, 0, eTweqType.kTweqTypeJoints, eTweqDo.kTweqDoHalt);
            }
            local mp = Object.Named("M-DoesPatrol");
            if (mp != 0 && !Object.HasMetaProperty(self, mp))
                Object.AddMetaProperty(self, mp);
        }
        else if (m == "startjenconv")
        {
            SetNextThought(15.0);
        }
        else if (m == "grabjen")
        {
            local jen = Object.Named("Jenivere");
            if (jen != 0)
                PostMessage(jen, "FollowBasso");
            GoNext();
        }
        Reply(1);
    }

    function OnTimer()
    {
        if (message().name != "Think")
            return;
        local delay = message().data.tofloat();
        if (delay <= 0.0)
            delay = 5.0;
        local origPos = Property.Get(self, "AI_IdleOrgn", "Original Location");
        ClearData("ThinkTimer");
        local rethought = false;

        if (Quest.Get("goal_state_0") == 0)
        {
            local gdoor = Object.Named("GatehouseDoor");
            local player = Object.Named("Player");
            if (gdoor != 0 && player != 0 &&
                (Object.Position(gdoor) - Object.Position(self)).Length() < 40.0 &&
                (Object.Position(self) - Object.Position(player)).Length() > 90.0)
            {
                Property.SetSimple(gdoor, "Locked", 1);
                local fgr = Object.Named("FrontGateRight");
                if (fgr != 0 && Property.Possessed(fgr, "KeyDst"))
                    Property.CopyFrom(gdoor, "KeyDst", fgr);
            }
        }
        else
        {
            if ((Object.Position(self) - origPos).Length() / delay < 0.5)
            {
                GoNext();
                rethought = true;
            }
        }

        if (!rethought)
            SetNextThought(delay);
    }
}

class GatehouseDoor extends SqRootScript
{
    function OnNowUnlocked()
    {
        if (Property.Possessed(self, "Locked"))
            Property.Remove(self, "Locked");
        if (Property.Possessed(self, "KeyDst"))
            Property.Remove(self, "KeyDst");
    }
}

class JenDoor extends SqRootScript
{
    function OnBeginScript()
    {
        if (!IsDataSet("Done"))
            SetData("Done", 0);
    }

    function OnWorldSelect()
    {
        local done = IsDataSet("Done") ? GetData("Done").tointeger() : 0;
        if (done == 0 && Quest.Get("goal_state_0") != 1)
        {
            local vo = Object.Named("gar0112");
            if (vo != 0)
                Sound.PlayVoiceOver(self, vo);
            SetData("Done", 1);
        }
    }

    function OnDoorOpening()
    {
        SetData("Done", 1);
    }
}

class WhistleCall extends SqRootScript
{
    function OnFrobInvEnd()
    {
        local aborted = false;
        try { aborted = message().Abort; } catch (e) {}
        if (aborted)
            return;

        local now = GetTime();
        if (IsDataSet("LastUse") && GetData("LastUse") == now)
            return;
        SetData("LastUse", now);

        local frobber = 0;
        try { frobber = message().Frobber; } catch (e) {}
        if (frobber == 0 || !Object.Exists(frobber))
            frobber = Object.Named("Player");
        local srcObj = (frobber != 0 && Object.Exists(frobber)) ? frobber : self;

        foreach (lnk in Link.GetAll("ScriptParams", self))
        {
            local maxDist = LinkTools.LinkGetData(lnk, "").tointeger();
            local dest = LinkDest(lnk);
            if (dest != 0 && Object.Exists(dest) &&
                (Object.Position(srcObj) - Object.Position(dest)).Length() < maxDist.tofloat() &&
                Quest.Get("goal_state_0") != 1)
            {
                Quest.Set("goal_state_0", 1, 0);
                AI.Signal(dest, "GoTo");
            }
        }
    }
}

class MapTipster extends SqRootScript
{
    function OnTurnOn()
    {
        local p = Object.Named("Player");
        if (p != 0)
            PostMessage(p, "CheckMap");
    }
}

class VisGemText extends SqRootScript
{
    function OnTurnOn()
    {
        local p = Object.Named("Player");
        if (p != 0)
            PostMessage(p, "VisGem");
    }
}

// ============================================================================
// MISSION 4: Framed
// ============================================================================

class TwoPickTraining extends SqRootScript
{
    function OnInvSelect() { Quest.Set("PickID", self, 0); }
    function OnInvDeSelect() { Quest.Set("PickID", 0, 0); }
}

class TwoPickDoorTraining extends SqRootScript
{
    function BuildLine(hintName, act1, act2)
    {
        local text = Data.GetString("PlayHint", hintName, "", "strings");
        local acts = [act1, act2];
        foreach (act in acts)
        {
            if (act == "")
                continue;
            local cmd = Data.GetString("PlayCmd", act + "_command", "", "strings");
            if (cmd != "" && DarkUI.IsCommandBound(cmd))
            {
                local label = Data.GetString("PlayAct", act, "", "strings");
                text += "\n" + label + " = " + DarkUI.DescribeKeyBinding(cmd);
            }
        }
        return text;
    }

    function UpdatePrompt()
    {
        if (!IsDataSet("CurActive") || GetData("CurActive").tointeger() != 1)
            return;
        if (IsDataSet("CurSelected") && GetData("CurSelected").tointeger() == 1)
        {
            local pickObj = IsDataSet("CurPickObj") ? GetData("CurPickObj").tointeger() : 0;
            local text = (pickObj == 0)
                ? BuildLine("SelectPickDoor", "CycleInventory", "Countercycle")
                : BuildLine("LockpickDoor2", "Use", "");
            DarkUI.TextMessage(text, 30000);
        }
        else
        {
            DarkUI.TextMessage("", 30000);
        }
    }

    function OnSim()
    {
        if (message().starting)
        {
            Quest.Set("PickID", 0, 0);
            Quest.SubscribeMsg(self, "PickID", 2);
            SetData("CurPickObj", 0);
            SetData("CurActive", 1);
            SetData("CurSelected", 0);
        }
    }

    function OnQuestChange()
    {
        if (message().m_pName.tolower() != "pickid")
            return;
        local p = Quest.Get("PickID");
        local cur = IsDataSet("CurPickObj") ? GetData("CurPickObj").tointeger() : 0;
        if (p == 0 || !Object.InheritsFrom(p, "Lockpick"))
        {
            if (cur != 0)
            {
                SetData("CurPickObj", 0);
                UpdatePrompt();
            }
        }
        else if (cur != p)
        {
            SetData("CurPickObj", p);
            UpdatePrompt();
        }
    }

    function OnWorldSelect() { SetData("CurSelected", 1); UpdatePrompt(); }
    function OnWorldDeSelect() { SetData("CurSelected", 0); UpdatePrompt(); }

    function OnNowUnlocked()
    {
        SetData("CurSelected", 0);
        UpdatePrompt();
        SetData("CurActive", 0);
    }
}

// ============================================================================
// MISSION 6: Eavesdropping
// ============================================================================

class SoundGuy extends SqRootScript
{
    function OnMessage()
    {
        local m = message().message.tolower();
        if (m.find("eaves") != 0 || m.len() < 6)
            return;
        local idxStr = m.slice(5);
        local idx = idxStr.tointeger();
        if (idx < 1 || idx > 9)
            return;

        foreach (lnk in Link.GetAll("ScriptParams", self))
        {
            local d = LinkTools.LinkGetData(lnk, "").tostring();
            if (d.find(idxStr) == 0 && !(idx == 1 && d.find("10") == 0))
            {
                local schemaName = d.slice(idxStr.len());
                local snd = Object.Named(schemaName);
                local dst = LinkDest(lnk);
                if (snd != 0 && dst != 0 && !Link.AnyExist("SoundDescription", dst, snd))
                    Link.Create("SoundDescription", dst, snd);
            }
        }
    }
}

class BadKey extends SqRootScript
{
    function OnContained()
    {
        if (message().event != 3 && message().container == Object.Named("Player"))
            PostMessage(message().container, "BadKey");
    }

    function OnFrobToolEnd()
    {
        if (message().DstObjId != 0)
            PostMessage(message().DstObjId, "fakekeyfrob");
    }
}

class PuttyKnife extends SqRootScript
{
    function OnFrobToolEnd()
    {
        if (message().DstObjId != 0)
            PostMessage(message().DstObjId, "puttyknifefrob");
    }
}

class KeyGuy extends SqRootScript
{
    function GetRoomPtr(tag)
    {
        foreach (lnk in Link.GetAll("ScriptParams", self))
        {
            if (LinkTools.LinkGetData(lnk, "") == tag)
                return LinkDest(lnk);
        }
        return 0;
    }

    function SetRoomPtr(tag, roomObj)
    {
        foreach (lnk in Link.GetAll("ScriptParams", self))
        {
            if (LinkTools.LinkGetData(lnk, "") == tag)
                Link.Destroy(lnk);
        }
        if (roomObj != 0 && Object.Exists(roomObj))
        {
            local lnk = Link.Create("ScriptParams", self, roomObj);
            LinkTools.LinkSetData(lnk, "", tag);
        }
    }

    function CheckReturned()
    {
        local rightRm = GetRoomPtr("keyrightroom");
        local curRm = GetRoomPtr("keycurroom");
        local player = Object.Named("Player");
        if (rightRm != 0 && rightRm == curRm && (player == 0 || !Link.AnyExist("Contains", player, self)))
            Quest.Set("goal_state_3", 1, 0);
        else
            Quest.Set("goal_state_3", 0, 0);
    }

    function OnSim()
    {
        if (message().starting)
        {
            SetData("Eavesdropped", 0);
            SetData("SaidReturn", 0);
        }
    }

    function OnMessage()
    {
        local m = message().message.tolower();
        if (m.find("eaves") == 0 && m.len() >= 6)
        {
            local idxStr = m.slice(5);
            foreach (lnk in Link.GetAll("ScriptParams", self))
            {
                if (LinkTools.LinkGetData(lnk, "").tostring() == idxStr)
                {
                    local fake = LinkDest(lnk);
                    if (fake != 0 && Object.Exists(fake))
                    {
                        Object.Teleport(self, Object.Position(fake), Object.Facing(fake));
                        foreach (clnk in Link.GetAll("~Contains", fake))
                        {
                            local holder = LinkDest(clnk);
                            local cdata = LinkTools.LinkGetData(clnk, "");
                            local nlnk = Link.Create("Contains", holder, self);
                            LinkTools.LinkSetData(nlnk, "", cdata);
                        }
                        Object.Destroy(fake);
                    }
                    SetRoomPtr("keyrightroom", GetRoomPtr("keycurroom"));
                    break;
                }
            }
        }
        else if (m == "heardit")
        {
            if (!IsDataSet("Eavesdropped") || GetData("Eavesdropped").tointeger() == 0)
            {
                SetData("Eavesdropped", 1);
                Property.SetSimple(self, "GameName", "Name_SDBoxKey");
            }
        }
    }

    function OnObjRoomTransit()
    {
        if (GetRoomPtr("keycurroom") != message().ToObjId)
            SetRoomPtr("keycurroom", message().ToObjId);
        CheckReturned();
    }

    function OnContained()
    {
        if (message().event != 3 && message().container == Object.Named("Player"))
        {
            CheckReturned();
            PostMessage(message().container, "gotthekey");
            if (!IsDataSet("SaidReturn") || GetData("SaidReturn").tointeger() == 0)
            {
                SetData("SaidReturn", 1);
                if (Quest.Get("goal_state_0") != 0)
                {
                    foreach (lnk in Link.GetAll("ScriptParams", self))
                    {
                        if (LinkTools.LinkGetData(lnk, "") == "returnme")
                        {
                            Sound.PlaySchemaAtObject(self, LinkDest(lnk), message().container, 0);
                            break;
                        }
                    }
                }
            }
        }
        else if (message().event == 3)
        {
            CheckReturned();
        }
    }

    function OnFrobToolEnd()
    {
        if (message().DstObjId != 0)
            PostMessage(message().DstObjId, "realkeyfrob");
    }
}

class WaxCube extends SqRootScript
{
    function SetModelIdx(idx)
    {
        if (Property.Possessed(self, "CfgTweqModels"))
        {
            local mdl = Property.Get(self, "CfgTweqModels", "Model " + idx).tostring();
            if (mdl != "")
                Property.SetSimple(self, "ModelName", mdl);
        }
    }

    function GetCombineType(obj)
    {
        if (obj != 0 && Property.Possessed(obj, "CombineType"))
            return Property.Get(obj, "CombineType").tostring();
        return "blankbad";
    }

    function MakeBlankPrint()
    {
        SetModelIdx(0);
        SetData("PrintType", 0);
        SetData("PrintName", "blank");
    }

    function MakeBadPrint(key)
    {
        SetModelIdx(1);
        SetData("PrintType", 1);
        SetData("PrintName", GetCombineType(key) + "wax");
        if (Quest.Get("goal_state_0") == 1 && (!IsDataSet("ScrewedUp") || GetData("ScrewedUp").tointeger() == 0))
        {
            foreach (lnk in Link.GetAll("ScriptParams", self))
            {
                if (LinkTools.LinkGetData(lnk, "") == "screwed")
                {
                    Sound.PlaySchemaAtObject(self, LinkDest(lnk), self, 0);
                    break;
                }
            }
            SetData("ScrewedUp", 1);
        }
    }

    function MakeGoodPrint(key)
    {
        SetModelIdx(2);
        SetData("PrintType", 2);
        SetData("PrintName", GetCombineType(key) + "wax");
        if (Quest.Get("goal_visible_1") == 1)
            Quest.Set("goal_visible_2", 1, 0);
        Quest.Set("goal_state_1", 1, 0);
    }

    function OnSim()
    {
        if (message().starting)
        {
            SetData("PrintType", 0);
            SetData("PrintName", "blank");
            SetData("ScrewedUp", 0);
        }
    }

    function OnMessage()
    {
        local m = message().message.tolower();
        if (m == "realkeyfrob" || m == "fakekeyfrob")
        {
            local key = message().from;
            if (key == 0 || !Object.InheritsFrom(key, "Key"))
            {
                MakeBlankPrint();
                return;
            }
            local isReal = false;
            foreach (lnk in Link.GetAll("ScriptParams", self, key))
            {
                if (LinkTools.LinkGetData(lnk, "") == "realkey")
                {
                    isReal = true;
                    break;
                }
            }
            if (isReal)
                MakeGoodPrint(key);
            else
                MakeBadPrint(key);
        }
        else if (m == "puttyknifefrob")
        {
            local knife = message().from;
            local carrier = (knife != 0 && Link.AnyExist("~Contains", knife)) ? LinkDest(Link.GetOne("~Contains", knife)) : Object.Named("Player");
            local pt = IsDataSet("PrintType") ? GetData("PrintType").tointeger() : 0;
            local archName = (pt == 2) ? "GoodWax" : (pt == 1 ? "BadWax" : "JunkWax");
            local arch = Object.Named(archName);
            if (arch != 0 && carrier != 0)
            {
                local wax = Object.Create(arch);
                local pname = IsDataSet("PrintName") ? GetData("PrintName").tostring() : "blank";
                Property.SetSimple(wax, "CombineType", pname);
                if (pt == 2)
                {
                    if (Quest.Get("goal_state_0") == 1)
                        Property.SetSimple(wax, "GameName", "Name_WaxBankKey");
                    foreach (lnk in Link.GetAll("ScriptParams", self))
                    {
                        if (LinkTools.LinkGetData(lnk, "") == "havewax")
                        {
                            local nl = Link.Create("ScriptParams", wax, LinkDest(lnk));
                            LinkTools.LinkSetData(nl, "", "havewax");
                        }
                    }
                }
                Container.Add(wax, carrier, 0, 1);
            }
            MakeBlankPrint();
        }
    }
}

class ListenClosely extends SqRootScript
{
    function SetPtr(tag, target)
    {
        foreach (lnk in Link.GetAll("ScriptParams", self))
        {
            if (LinkTools.LinkGetData(lnk, "") == tag)
                Link.Destroy(lnk);
        }
        if (target != 0 && Object.Exists(target))
        {
            local lnk = Link.Create("ScriptParams", self, target);
            LinkTools.LinkSetData(lnk, "", tag);
        }
    }

    function GetPtr(tag)
    {
        foreach (lnk in Link.GetAll("ScriptParams", self))
        {
            if (LinkTools.LinkGetData(lnk, "") == tag)
                return LinkDest(lnk);
        }
        return 0;
    }

    function FindTaggedLink(obj, tag)
    {
        foreach (lnk in Link.GetAll("ScriptParams", obj))
        {
            if (LinkTools.LinkGetData(lnk, "") == tag)
                return LinkDest(lnk);
        }
        return 0;
    }

    function HasKey()
    {
        local k = GetPtr("keyobject");
        return k != 0 && Object.Exists(k) && Link.AnyExist("Contains", self, k);
    }

    function HasWax()
    {
        local w = GetPtr("waxobject");
        return w != 0 && Object.Exists(w) && Link.AnyExist("Contains", self, w);
    }

    function PlayContextVO(stage)
    {
        local heard = IsDataSet("FinishedConversation") ? GetData("FinishedConversation").tointeger() : 0;
        local haveWax = HasWax();
        local haveKey = HasKey();

        if (stage == 1)
        {
            if (heard != 0 && !haveWax && !haveKey)
            {
                local vo = Object.Named("gar0607");
                if (vo != 0)
                    Sound.PlaySchemaAtObject(self, vo, self, 0);
                return;
            }
            if (haveKey)
            {
                local keyObj = GetPtr("keyobject");
                local s = FindTaggedLink(keyObj, "gotkey");
                if (s != 0)
                {
                    Sound.PlaySchemaAtObject(self, s, self, 0);
                    SetData("PlayedHaveKey", 1);
                    return;
                }
            }
            SetOneShotTimer("DummySounds2", 3.5);
        }
        else if (stage == 2)
        {
            if (haveWax)
            {
                local waxObj = GetPtr("waxobject");
                local s = FindTaggedLink(waxObj, "havewax");
                if (s != 0)
                    Sound.PlaySchemaAtObject(self, s, self, 0);
            }
        }
    }

    function OnBeginScript()
    {
        SetPtr("playroomloc", 0);
    }

    function OnSim()
    {
        if (!message().starting)
            return;

        SetData("FinishedConversation", 0);
        SetData("StartedConversation", 0);
        SetData("PathNumber", 0);
        SetData("PlayedHaveKey", 0);
        SetData("PlayedWon", 0);
        SetData("OughtaDoIt", 0);

        if (self != Object.Named("Player"))
        {
            local path = Data.RandInt(1, 9);
            if (Engine.ConfigIsDefined("eaves"))
            {
                local ref = int_ref();
                Engine.ConfigGetInt("eaves", ref);
                local cfg = ref.tointeger();
                if (cfg >= 1 && cfg <= 9)
                    path = cfg;
            }
            SetData("PathNumber", path);

            foreach (lnk in Link.GetAll("ScriptParams", self))
            {
                local tag = LinkTools.LinkGetData(lnk, "").tostring();
                local dst = LinkDest(lnk);
                if (dst == 0)
                    continue;
                if (tag == "convtrig")
                {
                    if (Link.AnyExist("ScriptParams", dst, dst))
                        LinkTools.LinkSetData(Link.GetOne("ScriptParams", dst, dst), "", path);
                }
                else if (tag == "soundset")
                {
                    PostMessage(dst, "eaves" + path);
                }
                else if (tag == "keyobj")
                {
                    SetPtr("keyobject", dst);
                    PostMessage(dst, "eaves" + path);
                }
            }
        }
    }

    function OnObjRoomTransit()
    {
        local toRoom = message().ToObjId;
        SetPtr("playroomloc", toRoom);

        local started = IsDataSet("StartedConversation") ? GetData("StartedConversation").tointeger() : 0;
        local finished = IsDataSet("FinishedConversation") ? GetData("FinishedConversation").tointeger() : 0;

        if (started != finished)
        {
            Quest.Set("goal_state_0", 3, 0);
        }
        else if (started == 0 && Quest.Get("goal_state_0") == 0 && toRoom != 0)
        {
            local isConvRoom = false;
            foreach (lnk in Link.GetAll("ScriptParams", toRoom, toRoom))
            {
                if (LinkTools.LinkGetData(lnk, "") == "convroom")
                {
                    isConvRoom = true;
                    break;
                }
            }
            if (isConvRoom)
            {
                SetData("StartedConversation", 1);
                local convObj = FindTaggedLink(toRoom, "convobj");
                SetPtr("converobject", convObj);
                if (convObj != 0 && Link.AnyExist("SoundDescription", convObj))
                {
                    local snd = LinkDest(Link.GetOne("SoundDescription", convObj));
                    if (snd != 0)
                    {
                        Sound.PlaySchemaAmbient(self, snd, 0);
                        SetPtr("bellsound", snd);
                    }
                }
            }
        }
    }

    function OnSchemaDone()
    {
        local convObj = GetPtr("converobject");
        local bellSnd = GetPtr("bellsound");
        local doneSchema = Object.Named(message().name);

        if ((convObj != 0 && message().targetObject == convObj) || (bellSnd != 0 && doneSchema != 0 && doneSchema == bellSnd))
        {
            if (convObj != 0 && Link.AnyExist("ScriptParams", convObj, convObj))
            {
                local p = LinkTools.LinkGetData(Link.GetOne("ScriptParams", convObj, convObj), "").tointeger();
                SetData("PathNumber", p);
                SetData("FinishedConversation", 1);
                Quest.Set("goal_visible_1", 1, 0);
                Quest.Set("goal_state_0", 1, 0);

                if (HasWax())
                {
                    Quest.Set("goal_visible_2", 1, 0);
                    Quest.Set("goal_visible_3", 1, 0);
                    PostMessage(GetPtr("waxobject"), "heardit");
                }
                SetOneShotTimer("DummySounds", 1.5);
                if (HasKey())
                    PostMessage(GetPtr("keyobject"), "heardit");
            }

            local next = (convObj != 0) ? FindTaggedLink(convObj, "convcont") : 0;
            SetPtr("converobject", next);
            if (next != 0 && Link.AnyExist("SoundDescription", next))
            {
                local snd = LinkDest(Link.GetOne("SoundDescription", next));
                if (snd != 0)
                {
                    Sound.PlaySchemaAtObject(self, snd, next, 0);
                    SetPtr("bellsound", snd);
                }
            }
            else
            {
                SetPtr("bellsound", 0);
            }
        }
        else if (IsDataSet("PlayedHaveKey") && GetData("PlayedHaveKey").tointeger() == 1)
        {
            SetData("PlayedHaveKey", 2);
            if (!HasWax())
            {
                local k = GetPtr("keyobject");
                local s = (k != 0) ? FindTaggedLink(k, "getwax") : 0;
                if (s != 0)
                    Sound.PlaySchemaAtObject(self, s, self, 0);
            }
        }
    }

    function OnTimer()
    {
        if (message().name == "DummySounds")
            PlayContextVO(1);
        else if (message().name == "DummySounds2")
            PlayContextVO(2);
    }

    function OnMessage()
    {
        local m = message().message.tolower();
        local fin = IsDataSet("FinishedConversation") ? GetData("FinishedConversation").tointeger() : 0;
        if (m == "gotthekey")
        {
            SetPtr("keyobject", message().from);
            if (fin != 0 && message().from != 0)
                PostMessage(message().from, "heardit");
        }
        else if (m == "gotthewax")
        {
            SetPtr("waxobject", message().from);
            if (fin != 0)
            {
                if (message().from != 0)
                    PostMessage(message().from, "heardit");
                Quest.Set("goal_visible_2", 1, 0);
                Quest.Set("goal_visible_3", 1, 0);
            }
            Quest.Set("goal_state_2", 1, 0);
        }
        else if (m == "lostthewax")
        {
            SetPtr("waxobject", 0);
            Quest.Set("goal_state_2", 0, 0);
        }
        else if (m == "badkey")
        {
            local pnum = IsDataSet("PathNumber") ? GetData("PathNumber").tointeger() : 0;
            if (pnum != 0 && GetPtr("keyobject") == 0 && message().from != 0 && Link.AnyExist("SoundDescription", message().from))
            {
                local snd = LinkDest(Link.GetOne("SoundDescription", message().from));
                if (snd != 0)
                    Sound.PlaySchemaAtObject(self, snd, self, 0);
            }
        }
    }

    function OnQuestChange()
    {
        if (message().m_pName.tolower() == "goal_state_2" && message().m_newValue == 1 &&
            (!IsDataSet("OughtaDoIt") || GetData("OughtaDoIt").tointeger() == 0))
        {
            SetData("OughtaDoIt", 1);
            local vo = Object.Named("gar0617");
            if (vo != 0)
                Sound.PlaySchemaAtObject(self, vo, self, 0);
        }

        if ((!IsDataSet("PlayedWon") || GetData("PlayedWon").tointeger() == 0) &&
            Quest.Get("goal_state_0") == 1 && Quest.Get("goal_state_1") == 1 &&
            Quest.Get("goal_state_2") == 1 && Quest.Get("goal_state_3") == 1 &&
            (Quest.Get("goal_state_4") == 1 || Quest.Get("goal_state_5") == 1))
        {
            SetData("PlayedWon", 1);
            local vo = Object.Named("gar0618");
            if (vo != 0)
                Sound.PlaySchemaAtObject(self, vo, self, 0);
        }
    }
}
