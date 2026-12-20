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
                Sound.PlaySchemaAtObject(jendoor, snd, jendoor);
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
        if (IsDataSet("WhistleCallLastUse") && GetData("WhistleCallLastUse") == now)
            return;
        SetData("WhistleCallLastUse", now);

        local frobber = 0;
        try { frobber = message().Frobber; } catch (e) {}
        if (frobber == 0 || !Object.Exists(frobber))
            frobber = Object.Named("Player");
        local srcObj = (frobber != 0 && Object.Exists(frobber)) ? frobber : self;

        local wr = Object.Named("M-WhistleResponse");
        foreach (lnk in Link.GetAll("ScriptParams", self))
        {
            local maxDist = LinkTools.LinkGetData(lnk, "").tointeger();
            local dest = LinkDest(lnk);
            if (wr != 0 && dest != 0 && Object.Exists(dest) && !Object.HasMetaProperty(dest, wr))
                continue;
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

function T2EavesLink(source, tag, destination = 0)
{
    foreach (link in Link.GetAll("ScriptParams", source, destination))
    {
        if (LinkTools.LinkGetData(link, "") == tag)
            return link;
    }
    return 0;
}

class ListenClosely extends SqRootScript
{
    function OnSim()
    {
        if (!message().starting || self != Object.Named("StartingPoint"))
            return;
        if (IsDataSet("Variant"))
        {
            local key = T2EavesLink(self, "keyobj");
            if (key)
                SendMessage(LinkDest(key), "T2EavesVariant", GetData("Variant"));
        }
        else
            Initialize();
    }

    function Initialize()
    {
        if (IsDataSet("Variant"))
            return true;

        local voice = T2EavesLink(self, "soundset");
        local key = T2EavesLink(self, "keyobj");
        local reveal = T2EavesLink(self, "convtrig");
        if (!voice || !key || !reveal)
            return false;

        local variant = Data.RandInt(1, 9);
        local debugVariant = int_ref();
        if (Engine.ConfigGetInt("eaves", debugVariant) &&
            debugVariant.tointeger() >= 1 && debugVariant.tointeger() <= 10)
            variant = debugVariant.tointeger();

        if (!SendMessage(LinkDest(voice), "T2EavesVariant", variant) ||
            !SendMessage(LinkDest(key), "T2EavesVariant", variant))
            return false;

        local marker = T2EavesLink(LinkDest(reveal), "", LinkDest(reveal));
        if (marker)
            LinkTools.LinkSetData(marker, "", variant.tostring());
        SetData("Variant", variant);
        return true;
    }

    function OnT2EavesEnter()
    {
        if (Quest.Get("goal_state_0") != 0 || IsDataSet("Line") || !Initialize())
            return;
        local bell = T2EavesLink(message().from, "convobj");
        if (bell)
            PlayLine(LinkDest(bell));
    }

    function OnT2EavesLeave()
    {
        if (!IsDataSet("Line") || Quest.Get("goal_state_0") != 0)
            return;

        ClearData("Line");
        ClearData("Schema");
        Sound.HaltSchema(self);
        Quest.Set("goal_state_0", 3);
    }

    function PlayLine(node)
    {
        local link = Link.GetOne("SoundDescription", node);
        if (!link)
            return;
        local schema = LinkDest(link);
        if (Object.InheritsFrom(schema, "KARRAS_SCRIPTED"))
            T2BufferSpeechSchema(schema, "KARRAS_SCRIPTED");
        SetData("Line", node);
        SetData("Schema", schema);
        if (!Sound.PlaySchemaAmbient(self, schema))
        {
            ClearData("Line");
            ClearData("Schema");
        }
    }

    function OnSchemaDone()
    {
        if (!IsDataSet("Schema") ||
            Object.GetName(GetData("Schema")).tolower() != message().name.tolower())
            return;

        local node = GetData("Line");
        ClearData("Schema");

        // The key-location line has the authored self-link.
        if (Link.AnyExist("ScriptParams", node, node) && Quest.Get("goal_state_0") == 0)
        {
            Quest.Set("goal_state_0", 1);
            Quest.Set("goal_visible_1", 1);
            local key = LinkDest(T2EavesLink(self, "keyobj"));
            if (Link.AnyExist("Contains", Object.Named("Player"), key))
                SendMessage(key, "HeardIt");
            local wax = T2EavesLink(self, "waxobject");
            if (wax)
            {
                SendMessage(LinkDest(wax), "HeardIt");
                Quest.Set("goal_visible_3", 1);
            }
            if (Quest.Get("goal_state_1") == 1)
                Quest.Set("goal_visible_2", 1);
        }

        local next = T2EavesLink(node, "convcont");
        if (next)
            PostMessage(self, "T2EavesNext", LinkDest(next));
        else
        {
            ClearData("Line");
            if (Quest.Get("goal_state_0") == 1)
                SetOneShotTimer("KeyHint", 1.0);
        }
    }

    function OnT2EavesNext()
    {
        if (IsDataSet("Line"))
            PlayLine(message().data);
    }

    function OnTimer()
    {
        if (message().name == "KeyHint")
            Sound.PlaySchemaAmbient(self, "gar0607");
    }

    function OnT2EavesWaxChanged()
    {
        local player = Object.Named("Player");
        local current = T2EavesLink(self, "waxobject");
        if (current)
            Link.Destroy(current);

        foreach (link in Link.GetAll("Contains", player))
        {
            local wax = LinkDest(link);
            if (!Object.InheritsFrom(wax, "GoodWax"))
                continue;
            local waxLink = Link.Create("ScriptParams", self, wax);
            if (waxLink)
                LinkTools.LinkSetData(waxLink, "", "waxobject");
            Quest.Set("goal_state_2", 1);
            if (Quest.Get("goal_state_0") == 1)
            {
                SendMessage(wax, "HeardIt");
                Quest.Set("goal_visible_3", 1);
            }
            if (!IsDataSet("WaxHintPlayed"))
            {
                SetData("WaxHintPlayed", true);
                Sound.PlaySchemaAmbient(self, "gar0617");
            }
            return;
        }
        Quest.Set("goal_state_2", 0);
    }

    function OnT2EavesBadKey()
    {
        if (Quest.Get("goal_state_0") == 1)
        {
            local hint = Link.GetOne("SoundDescription", message().from);
            if (hint)
                Sound.PlaySchemaAmbient(self, LinkDest(hint));
        }
    }
}

class T2EavesListeningRoom extends SqRootScript
{
    function OnPlayerRoomEnter()
    {
        PostMessage("StartingPoint", "T2EavesEnter");
    }

    function OnPlayerRoomExit()
    {
        local room = message().ToObjId;
        if (room == 0 || !T2EavesLink(room, "convroom", room))
            PostMessage("StartingPoint", "T2EavesLeave");
    }
}

class SoundGuy extends SqRootScript
{
    function OnT2EavesVariant()
    {
        local prefix = message().data.tostring();
        foreach (link in Link.GetAll("ScriptParams", self))
        {
            local data = LinkTools.LinkGetData(link, "");
            if (data == null || data.len() <= prefix.len() ||
                data.slice(0, prefix.len()) != prefix ||
                (data[prefix.len()] >= 48 && data[prefix.len()] <= 57))
                continue;

            local schema = Object.Named(data.slice(prefix.len()));
            if (schema)
            {
                local node = LinkDest(link);
                if (!Link.AnyExist("SoundDescription", node, schema))
                    Link.Create("SoundDescription", node, schema);
                Reply(Link.AnyExist("SoundDescription", node, schema));
            }
            return;
        }
    }
}

class KeyGuy extends SqRootScript
{
    function OnT2EavesVariant()
    {
        // Original room objects containing the ten authored decoy positions.
        local returnRooms = ["Acolytes", "Barracks", "UpperCathedral", "RobotVoiceover", "EastTop",
            "WestTop", "Shack", "CenterSanct", "Closet1", "Catacombs"];
        local room = Object.Named(returnRooms[message().data.tointeger() - 1]);
        if (IsDataSet("Placed"))
        {
            if (!IsDataSet("ReturnRoom"))
                SetData("ReturnRoom", room);
            Reply(true);
            return;
        }

        local replacement = T2EavesLink(self, message().data.tostring());
        if (!replacement)
            return;
        local decoy = LinkDest(replacement);
        local containing = Link.GetOne("~Contains", decoy);
        local result;
        if (containing)
        {
            local owner = LinkDest(containing);
            result = Container.Add(self, owner, Container.IsHeld(owner, decoy), 0);
        }
        else
            result = Object.Teleport(self, vector(), vector(), decoy);
        if (result < 0)
            return;

        Object.Destroy(decoy);
        SetData("Placed", true);
        SetData("ReturnRoom", room);
        SetData("CurrentRoom", room);
        Reply(true);
    }

    function OnHeardIt()
    {
        Property.SetSimple(self, "GameName", "Name_SDBoxKey");
    }

    function OnContained()
    {
        if (message().container != Object.Named("Player"))
            return;
        if (message().event == eContainsEvent.kContainAdd)
        {
            SetData("WasHeld", true);
            if (Quest.Get("goal_state_0") == 1)
            {
                OnHeardIt();
                local hint = T2EavesLink(self, "returnme");
                if (hint)
                    Sound.PlaySchemaAmbient(self, LinkDest(hint));
            }
        }
        PostMessage(self, "T2EavesCheckReturn");
    }

    function OnObjRoomTransit()
    {
        SetData("CurrentRoom", message().ToObjId);
        if (IsDataSet("WasHeld"))
            PostMessage(self, "T2EavesCheckReturn");
    }

    function OnT2EavesCheckReturn()
    {
        if (!IsDataSet("WasHeld") || !IsDataSet("ReturnRoom") || !GetData("ReturnRoom"))
            return;
        local returned = IsDataSet("CurrentRoom") && GetData("CurrentRoom") == GetData("ReturnRoom") &&
            !Link.AnyExist("Contains", Object.Named("Player"), self);
        Quest.Set("goal_state_3", returned ? 1 : 0);
    }

    function OnFrobToolEnd()
    {
        local aborted = false;
        try { aborted = message().Abort; } catch (e) {}
        if (!aborted && message().DstObjId)
            PostMessage(message().DstObjId, "RealKeyFrob");
    }
}

class BadKey extends SqRootScript
{
    function OnContained()
    {
        if (message().event == eContainsEvent.kContainAdd && message().container == Object.Named("Player"))
            PostMessage("StartingPoint", "T2EavesBadKey");
    }

    function OnFrobToolEnd()
    {
        local aborted = false;
        try { aborted = message().Abort; } catch (e) {}
        if (!aborted && message().DstObjId)
            PostMessage(message().DstObjId, "FakeKeyFrob");
    }
}

class PuttyKnife extends SqRootScript
{
    function OnFrobToolEnd()
    {
        local aborted = false;
        try { aborted = message().Abort; } catch (e) {}
        if (!aborted && message().DstObjId)
            PostMessage(message().DstObjId, "PuttyKnifeFrob");
    }
}

class WaxCube extends SqRootScript
{
    function OnRealKeyFrob() { PressKey(message().from); }
    function OnFakeKeyFrob() { PressKey(message().from); }

    function PressKey(key)
    {
        local kind = 0;
        if (key && Object.InheritsFrom(key, "Key"))
            kind = T2EavesLink(self, "realkey", key) ? 2 : 1;

        SetData("Impression", kind);
        local combineType = kind && Property.Possessed(key, "CombineType")
            ? Property.Get(key, "CombineType") : "";
        SetData("CombineType", kind ? combineType + "wax" : "blank");
        local model = Property.Get(self, "CfgTweqModels", "Model " + kind);
        if (typeof model == "string" && model.len())
            Property.SetSimple(self, "ModelName", model);

        if (kind == 2)
        {
            Quest.Set("goal_state_1", 1);
            if (Quest.Get("goal_visible_1") == 1)
                Quest.Set("goal_visible_2", 1);
        }
        else if (kind == 1 && !IsDataSet("BadHintPlayed"))
        {
            SetData("BadHintPlayed", true);
            local hint = T2EavesLink(self, "screwed");
            if (hint)
                Sound.PlaySchemaAmbient(self, LinkDest(hint));
        }
    }

    function OnPuttyKnifeFrob()
    {
        local held = Link.GetOne("~Contains", message().from);
        if (!held)
            return;
        local owner = LinkDest(held);
        local kind = IsDataSet("Impression") ? GetData("Impression") : 0;
        local archetypes = ["JunkWax", "BadWax", "GoodWax"];
        local wax = Object.Create(archetypes[kind]);
        if (!wax)
            return;
        Property.SetSimple(wax, "CombineType", IsDataSet("CombineType") ? GetData("CombineType") : "blank");
        if (kind == 2)
        {
            local hint = T2EavesLink(self, "havewax");
            if (hint)
            {
                local hintLink = Link.Create("ScriptParams", wax, LinkDest(hint));
                if (hintLink)
                    LinkTools.LinkSetData(hintLink, "", "havewax");
            }
        }
        if (Container.Add(wax, owner, 0, 0) < 0)
            Object.Destroy(wax);
    }
}
