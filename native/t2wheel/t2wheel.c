#include "dark_x64.h"

/*
 * t2wheel-windows-x86_64.dll
 *
 * Freestanding 64-bit Dark Engine script module (OSM) for
 * Thief: The Dark Project Remastered (KEX engine).
 *
 * Appends Thief II weapons and tools to Nightdive's native in-memory action
 * wheels when Thief II (or a converted FM) loads this module via dark.gam.dml,
 * and restores the original Thief I wheel definitions on ScriptModuleTerm.
 *
 * Zero CRT / Win32 imports.
 */

/* ============================================================================
 * Verified Thief1Remastered.exe action wheel structures
 * ============================================================================ */

typedef struct KexStr {
    char        inline_buf[16];
    const char* data;
    uint64_t    len;
    uint64_t    alloc_size;
} KexStr;

_Static_assert(sizeof(KexStr) == 0x28, "KexStr must be 0x28 bytes");
_Static_assert(offsetof(KexStr, data) == 0x10, "KexStr.data must be at +0x10");

typedef struct KexWheelEntry {
    KexStr  displayName;
    KexStr  archetypeName;
    KexStr  description;
    int32_t objId;
    int32_t count;
    uint8_t isDynamic;
    uint8_t pad[7];
} KexWheelEntry;

_Static_assert(sizeof(KexWheelEntry) == 0x88, "KexWheelEntry must be 0x88 bytes");
_Static_assert(offsetof(KexWheelEntry, displayName) == 0x00, "displayName at +0x00");
_Static_assert(offsetof(KexWheelEntry, archetypeName) == 0x28, "archetypeName at +0x28");
_Static_assert(offsetof(KexWheelEntry, description) == 0x50, "description at +0x50");
_Static_assert(offsetof(KexWheelEntry, objId) == 0x78, "objId at +0x78");
_Static_assert(offsetof(KexWheelEntry, count) == 0x7c, "count at +0x7c");
_Static_assert(offsetof(KexWheelEntry, isDynamic) == 0x80, "isDynamic at +0x80");

typedef struct KexArrayWheelEntry {
    KexWheelEntry* data;
    uint32_t       capacity;
    uint32_t       count;
    uint32_t       grow;
    uint32_t       pad;
} KexArrayWheelEntry;

_Static_assert(sizeof(KexArrayWheelEntry) == 0x18, "KexArrayWheelEntry must be 0x18 bytes");
_Static_assert(offsetof(KexArrayWheelEntry, count) == 0x0c, "count at +0x0c");

typedef struct KexWheelRenderSlot {
    uint32_t    index;
    uint8_t     owned;
    uint8_t     enabled;
    uint8_t     pad0[2];
    uint32_t    count;
    uint32_t    pad1;
    const char* archetype;
    const char* displayName;
    const char* description;
    void*       tex0;
    void*       tex1;
    int32_t     objId;
    uint32_t    pad2;
} KexWheelRenderSlot;

_Static_assert(sizeof(KexWheelRenderSlot) == 0x40, "KexWheelRenderSlot must be 0x40 bytes");
_Static_assert(offsetof(KexWheelRenderSlot, archetype) == 0x10, "archetype at +0x10");
_Static_assert(offsetof(KexWheelRenderSlot, displayName) == 0x18, "displayName at +0x18");
_Static_assert(offsetof(KexWheelRenderSlot, description) == 0x20, "description at +0x20");
_Static_assert(offsetof(KexWheelRenderSlot, tex0) == 0x28, "tex0 at +0x28");
_Static_assert(offsetof(KexWheelRenderSlot, tex1) == 0x30, "tex1 at +0x30");
_Static_assert(offsetof(KexWheelRenderSlot, objId) == 0x38, "objId at +0x38");

typedef struct KexArrayRenderSlot {
    KexWheelRenderSlot* data;
    uint32_t            capacity;
    uint32_t            count;
    uint32_t            grow;
    uint32_t            pad;
} KexArrayRenderSlot;

_Static_assert(sizeof(KexArrayRenderSlot) == 0x18, "KexArrayRenderSlot must be 0x18 bytes");

typedef struct KexWheel {
    uint32_t           id;
    int32_t            selected;
    int32_t            field_08;
    float              field_0c;
    float              field_10;
    uint32_t           pad;
    KexArrayRenderSlot slots;
} KexWheel;

_Static_assert(sizeof(KexWheel) == 0x30, "KexWheel must be 0x30 bytes");
_Static_assert(offsetof(KexWheel, slots) == 0x18, "slots at +0x18");

typedef void (*InitWheelFn)(KexWheel* dst, const KexArrayWheelEntry* src);
typedef void (*RefDtorFn)(void* obj, int32_t flags);

/* ActionWheel offsets verified in Thief1Remastered.exe */
enum {
    AW_OFF_WHEELS_DATA  = 0xb0,
    AW_OFF_WHEELS_COUNT = 0xbc,
    AW_OFF_HOVERED0     = 0x240,
    AW_OFF_HOVERED1     = 0x244,
    MAX_WHEEL_ENTRIES   = 32,
    MAX_BASE_ENTRIES    = 24
};

/* ============================================================================
 * Thief II additions
 * ============================================================================ */

typedef struct T2WheelAddition {
    const char* displayName;
    const char* archetypeName;
    const char* description;
} T2WheelAddition;

static const T2WheelAddition g_t2_weapon_adds[] = {
    {
        "Vine Arrow",
        "VineArrow",
        "Produced by Viktoria's magic. This arrow can take root on grillwork as well as any surface a normal rope arrow could stick in."
    }
};

static const T2WheelAddition g_t2_tool_adds[] = {
    {
        "Flare",
        "Flare",
        "Each flare will illuminate your surroundings for a short period of time."
    },
    {
        "Flash Mine",
        "FlashMine",
        "This grenade has a proximity sensor, and will produce a blinding flash when approached."
    },
    {
        "Invisibility Potion",
        "InvisiPotion",
        "This potion makes you invisible! Beware that it only lasts a few seconds, and does not make you inaudible."
    },
    {
        "Slow-fall Potion",
        "SlowFallPotion",
        "This potion arrests some of your downward velocity when taken, and reduces the effect of gravity."
    },
    {
        "Scouting Orb",
        "CameraGrenade",
        "Connects to Garrett's mechanical eye using aetheric vibrations when dropped or thrown, allowing him to see from its location. USE key leaves this view."
    },
    {
        "Frogbeast Egg",
        "FrogEgg",
        "Smuggled into the city at great expense by Viktoria's agents, these items will burst soggily when thrown and produce a frog-beast, who will ally with you."
    },
    {
        "Explosive Charge",
        "ExplosiveCharge",
        "A Mechanist explosive charge."
    },
    {
        "Healing Fruit",
        "HealingFruit",
        "Restores a small amount of health when eaten."
    }
};

/* ============================================================================
 * Module state
 * ============================================================================ */

static MPrintfFn          g_mprintf          = 0;
static IScriptMan*        g_script_man       = 0;
static char               g_module_name[256] = "t2wheel";

static KexArrayWheelEntry* g_weapon_wheel_defs = 0;
static KexArrayWheelEntry* g_tool_wheel_defs   = 0;
static InitWheelFn         g_init_wheel_fn     = 0;
static uint8_t**           g_action_wheel_ptr  = 0;

static KexWheelEntry      g_t2_weapons[MAX_WHEEL_ENTRIES];
static KexWheelEntry      g_t2_tools[MAX_WHEEL_ENTRIES];
static KexArrayWheelEntry g_t2_weapon_arr = { g_t2_weapons, MAX_WHEEL_ENTRIES, 0, MAX_WHEEL_ENTRIES, 0 };
static KexArrayWheelEntry g_t2_tool_arr   = { g_t2_tools,   MAX_WHEEL_ENTRIES, 0, MAX_WHEEL_ENTRIES, 0 };
static int                g_applied       = 0;

/* ============================================================================
 * Freestanding helpers
 * ============================================================================ */

static void zero_bytes(void* dst, size_t n) {
    volatile uint8_t* p = (volatile uint8_t*)dst;
    for (size_t i = 0; i < n; ++i) {
        p[i] = 0;
    }
}

static char ascii_tolower(char c) {
    if (c >= 'A' && c <= 'Z') {
        return (char)(c + ('a' - 'A'));
    }
    return c;
}

static int str_ieq(const char* a, const char* b) {
    if (!a || !b) {
        return 0;
    }
    while (*a != '\0' && *b != '\0') {
        if (ascii_tolower(*a) != ascii_tolower(*b)) {
            return 0;
        }
        ++a;
        ++b;
    }
    return *a == *b;
}

static size_t str_len(const char* s) {
    size_t n = 0;
    if (!s) {
        return 0;
    }
    while (s[n] != '\0') {
        ++n;
    }
    return n;
}

static uint16_t read_u16_le(const uint8_t* p) {
    return (uint16_t)((uint16_t)p[0] | ((uint16_t)p[1] << 8));
}

static uint32_t read_u32_le(const uint8_t* p) {
    return (uint32_t)p[0]
         | ((uint32_t)p[1] << 8)
         | ((uint32_t)p[2] << 16)
         | ((uint32_t)p[3] << 24);
}

static int32_t read_i32_le(const uint8_t* p) {
    return (int32_t)read_u32_le(p);
}

static uintptr_t resolve_rip_rel(const uint8_t* disp_addr, size_t next_offset_from_disp) {
    int32_t disp = read_i32_le(disp_addr);
    return (uintptr_t)(disp_addr + next_offset_from_disp + (intptr_t)disp);
}

static int guid_equal(const DarkGuid* a, const DarkGuid* b) {
    if (!a || !b) {
        return 0;
    }
    if (a == b) {
        return 1;
    }
    const uint8_t* pa = (const uint8_t*)a;
    const uint8_t* pb = (const uint8_t*)b;
    for (size_t i = 0; i < sizeof(DarkGuid); ++i) {
        if (pa[i] != pb[i]) {
            return 0;
        }
    }
    return 1;
}

/* ============================================================================
 * PE locating & AOB scanning (no Win32 imports)
 * ============================================================================ */

static const uint8_t* find_pe_base_from_ptr(uintptr_t ptr) {
    uintptr_t cand = ptr & ~(uintptr_t)0xFFFFu;
    const size_t max_steps = 1024; /* 64 MiB backwards */

    for (size_t step = 0; step < max_steps && cand != 0; ++step) {
        const uint8_t* b = (const uint8_t*)cand;
        if (b[0] == 'M' && b[1] == 'Z') {
            uint32_t lfanew = read_u32_le(b + 0x3c);
            if (lfanew >= 0x40u && lfanew <= 0x1000u) {
                const uint8_t* pe = b + lfanew;
                if (pe[0] == 'P' && pe[1] == 'E' && pe[2] == 0 && pe[3] == 0) {
                    uint16_t machine = read_u16_le(pe + 4);
                    uint16_t magic   = read_u16_le(pe + 24);
                    if (machine == 0x8664u && magic == 0x020Bu) {
                        return b;
                    }
                }
            }
        }
        cand -= 0x10000u;
    }
    return 0;
}

static int find_text_section(const uint8_t* base, const uint8_t** out_start, size_t* out_size) {
    uint32_t lfanew   = read_u32_le(base + 0x3c);
    const uint8_t* pe = base + lfanew;
    uint16_t num_sec  = read_u16_le(pe + 6);
    uint16_t opt_sz   = read_u16_le(pe + 20);
    const uint8_t* sec = pe + 24 + opt_sz;

    for (uint16_t i = 0; i < num_sec; ++i) {
        const uint8_t* sh = sec + (size_t)i * 40u;
        if (sh[0] == '.' && sh[1] == 't' && sh[2] == 'e' && sh[3] == 'x' && sh[4] == 't' && sh[5] == 0) {
            uint32_t vsz   = read_u32_le(sh + 8);
            uint32_t vaddr = read_u32_le(sh + 12);
            if (vsz > 0) {
                *out_start = base + vaddr;
                *out_size  = (size_t)vsz;
                return 1;
            }
        }
    }
    return 0;
}

static const uint8_t* aob_find_unique(
    const uint8_t* haystack,
    size_t haystack_len,
    const uint8_t* pat,
    const uint8_t* mask,
    size_t pat_len
) {
    if (!haystack || !pat || !mask || pat_len == 0 || haystack_len < pat_len) {
        return 0;
    }
    const uint8_t* found = 0;
    size_t limit = haystack_len - pat_len;
    for (size_t i = 0; i <= limit; ++i) {
        int ok = 1;
        for (size_t j = 0; j < pat_len; ++j) {
            if (mask[j] && haystack[i + j] != pat[j]) {
                ok = 0;
                break;
            }
        }
        if (ok) {
            if (found != 0) {
                return 0; /* ambiguous match */
            }
            found = haystack + i;
        }
    }
    return found;
}

static int resolve_engine_symbols(IScriptMan* sm) {
    if (!sm || !sm->vtbl) {
        return 0;
    }
    uintptr_t vtbl_addr = (uintptr_t)sm->vtbl;
    const uint8_t* base = find_pe_base_from_ptr(vtbl_addr);
    if (!base) {
        if (g_mprintf) {
            g_mprintf("[T2Wheel] Failed to locate Thief1Remastered.exe PE header.\n");
        }
        return 0;
    }

    const uint8_t* text_start = 0;
    size_t text_size = 0;
    if (!find_text_section(base, &text_start, &text_size)) {
        if (g_mprintf) {
            g_mprintf("[T2Wheel] Failed to locate .text section.\n");
        }
        return 0;
    }

    /* Sig 1: ActionWheel_Init 3x InitWheel calls (76 bytes at 0x14047fc45) */
    static const uint8_t sig1[76] = {
        0x48, 0x8d, 0x15, 0x00, 0x00, 0x00, 0x00,
        0x48, 0x8d, 0x0d, 0x00, 0x00, 0x00, 0x00,
        0xe8, 0x00, 0x00, 0x00, 0x00,
        0x48, 0x8d, 0x15, 0x00, 0x00, 0x00, 0x00,
        0x48, 0x8d, 0x0d, 0x00, 0x00, 0x00, 0x00,
        0xe8, 0x00, 0x00, 0x00, 0x00,
        0x48, 0x8d, 0x15, 0x00, 0x00, 0x00, 0x00,
        0x48, 0x8d, 0x0d, 0x00, 0x00, 0x00, 0x00,
        0xe8, 0x00, 0x00, 0x00, 0x00,
        0x48, 0x8d, 0xbb, 0xb0, 0x00, 0x00, 0x00,
        0x8b, 0x57, 0x08,
        0x8b, 0x47, 0x0c,
        0xff, 0xc0,
        0x3b, 0xc2,
        0x72, 0x0a
    };
    static const uint8_t mask1[76] = {
        1, 1, 1, 0, 0, 0, 0,
        1, 1, 1, 0, 0, 0, 0,
        1, 0, 0, 0, 0,
        1, 1, 1, 0, 0, 0, 0,
        1, 1, 1, 0, 0, 0, 0,
        1, 0, 0, 0, 0,
        1, 1, 1, 0, 0, 0, 0,
        1, 1, 1, 0, 0, 0, 0,
        1, 0, 0, 0, 0,
        1, 1, 1, 1, 1, 1, 1,
        1, 1, 1,
        1, 1, 1,
        1, 1,
        1, 1,
        1, 1
    };

    const uint8_t* m1 = aob_find_unique(text_start, text_size, sig1, mask1, sizeof(sig1));
    if (!m1) {
        if (g_mprintf) {
            g_mprintf("[T2Wheel] ActionWheel_Init signature not matched (or ambiguous); wheels unchanged.\n");
        }
        return 0;
    }

    uintptr_t fn0 = resolve_rip_rel(m1 + 15, 4);
    uintptr_t fn1 = resolve_rip_rel(m1 + 34, 4);
    uintptr_t fn2 = resolve_rip_rel(m1 + 53, 4);
    if (fn0 != fn1 || fn0 != fn2) {
        if (g_mprintf) {
            g_mprintf("[T2Wheel] InitWheel call target mismatch; aborting.\n");
        }
        return 0;
    }

    /* Sig 2: g_actionWheel global load (30 bytes at 0x14047f374) */
    static const uint8_t sig2[30] = {
        0x48, 0x8b, 0x0d, 0x00, 0x00, 0x00, 0x00,
        0x48, 0x8b, 0x01,
        0xba, 0x02, 0x00, 0x00, 0x00,
        0xff, 0x50, 0x38,
        0xeb, 0x0a,
        0xe8, 0x00, 0x00, 0x00, 0x00,
        0xe8, 0x00, 0x00, 0x00, 0x00
    };
    static const uint8_t mask2[30] = {
        1, 1, 1, 0, 0, 0, 0,
        1, 1, 1,
        1, 1, 1, 1, 1,
        1, 1, 1,
        1, 1,
        1, 0, 0, 0, 0,
        1, 0, 0, 0, 0
    };

    const uint8_t* m2 = aob_find_unique(text_start, text_size, sig2, mask2, sizeof(sig2));
    if (!m2) {
        if (g_mprintf) {
            g_mprintf("[T2Wheel] g_actionWheel signature not matched (or ambiguous); wheels unchanged.\n");
        }
        return 0;
    }

    g_weapon_wheel_defs = (KexArrayWheelEntry*)resolve_rip_rel(m1 + 3, 4);
    g_tool_wheel_defs   = (KexArrayWheelEntry*)resolve_rip_rel(m1 + 22, 4);
    g_init_wheel_fn     = (InitWheelFn)fn0;
    g_action_wheel_ptr  = (uint8_t**)resolve_rip_rel(m2 + 3, 4);

    return (g_weapon_wheel_defs && g_tool_wheel_defs && g_init_wheel_fn && g_action_wheel_ptr);
}

/* ============================================================================
 * Wheel entry manipulation
 * ============================================================================ */

static void release_refcounted(void** slot) {
    void* p = *slot;
    if (!p) {
        return;
    }
    *slot = 0;
    int32_t* ref_ptr = (int32_t*)((uint8_t*)p + 8);
    if (__sync_fetch_and_sub(ref_ptr, 1) == 1) {
        void** vtbl = *(void***)p;
        if (vtbl && vtbl[0]) {
            RefDtorFn dtor = (RefDtorFn)vtbl[0];
            dtor(p, 1);
        }
    }
}

static int replace_wheel(uint8_t* aw, uint32_t wheel_idx, const KexArrayWheelEntry* src) {
    if (!aw || !g_init_wheel_fn || !src || !src->data || src->count == 0 || src->count > 64) {
        return 0;
    }
    uint32_t wheels_count = *(const uint32_t*)(aw + AW_OFF_WHEELS_COUNT);
    KexWheel* wheels_data = *(KexWheel* const*)(aw + AW_OFF_WHEELS_DATA);
    if (!wheels_data || wheel_idx >= wheels_count) {
        return 0;
    }

    KexWheel* wheel = &wheels_data[wheel_idx];
    if (wheel->slots.data) {
        for (uint32_t i = 0; i < wheel->slots.count; ++i) {
            release_refcounted(&wheel->slots.data[i].tex1);
            release_refcounted(&wheel->slots.data[i].tex0);
        }
    }

    wheel->slots.count = 0;
    wheel->selected    = 0;
    *(int32_t*)(aw + AW_OFF_HOVERED0) = -1;
    *(int32_t*)(aw + AW_OFF_HOVERED1) = -1;

    g_init_wheel_fn(wheel, src);
    return 1;
}

static void init_entry_from_existing(KexWheelEntry* dst, const KexWheelEntry* src) {
    zero_bytes(dst, sizeof(*dst));
    dst->displayName.data   = src->displayName.data;
    dst->displayName.len    = src->displayName.len;
    dst->archetypeName.data = src->archetypeName.data;
    dst->archetypeName.len  = src->archetypeName.len;
    dst->description.data   = src->description.data;
    dst->description.len    = src->description.len;
    dst->objId              = src->objId;
    dst->count              = src->count;
    dst->isDynamic          = src->isDynamic;
}

static void init_entry_from_add(KexWheelEntry* dst, const T2WheelAddition* add) {
    zero_bytes(dst, sizeof(*dst));
    dst->displayName.data   = add->displayName;
    dst->displayName.len    = str_len(add->displayName);
    dst->archetypeName.data = add->archetypeName;
    dst->archetypeName.len  = str_len(add->archetypeName);
    dst->description.data   = add->description;
    dst->description.len    = str_len(add->description);
    dst->objId              = 0;
    dst->count              = 0;
    dst->isDynamic          = 0;
}

static uint32_t build_merged_array(
    KexWheelEntry* out_buf,
    const KexArrayWheelEntry* base_arr,
    const T2WheelAddition* adds,
    size_t add_count
) {
    uint32_t base_n = base_arr->count;
    if (!base_arr->data || base_n == 0 || base_n > MAX_BASE_ENTRIES) {
        return 0;
    }

    uint32_t out_n = 0;
    for (uint32_t i = 0; i < base_n; ++i) {
        init_entry_from_existing(&out_buf[out_n++], &base_arr->data[i]);
    }

    for (size_t a = 0; a < add_count; ++a) {
        if (out_n >= MAX_WHEEL_ENTRIES) {
            break;
        }
        int exists = 0;
        for (uint32_t i = 0; i < out_n; ++i) {
            if (str_ieq(out_buf[i].archetypeName.data, adds[a].archetypeName)) {
                exists = 1;
                break;
            }
        }
        if (!exists) {
            init_entry_from_add(&out_buf[out_n++], &adds[a]);
        }
    }

    return out_n;
}

static void apply_t2_wheels(void) {
    if (!g_weapon_wheel_defs || !g_tool_wheel_defs || !g_action_wheel_ptr) {
        return;
    }
    uint8_t* aw = *g_action_wheel_ptr;
    if (!aw) {
        if (g_mprintf) {
            g_mprintf("[T2Wheel] g_actionWheel is NULL; skipping wheel update.\n");
        }
        return;
    }

    uint32_t w_count = build_merged_array(
        g_t2_weapons,
        g_weapon_wheel_defs,
        g_t2_weapon_adds,
        sizeof(g_t2_weapon_adds) / sizeof(g_t2_weapon_adds[0])
    );
    uint32_t t_count = build_merged_array(
        g_t2_tools,
        g_tool_wheel_defs,
        g_t2_tool_adds,
        sizeof(g_t2_tool_adds) / sizeof(g_t2_tool_adds[0])
    );

    if (w_count == 0 || t_count == 0) {
        if (g_mprintf) {
            g_mprintf("[T2Wheel] Unexpected base wheel counts (weapons=%u tools=%u); aborting.\n", w_count, t_count);
        }
        return;
    }

    g_t2_weapon_arr.count = w_count;
    g_t2_tool_arr.count   = t_count;

    int ok_w = replace_wheel(aw, 0, &g_t2_weapon_arr);
    int ok_t = replace_wheel(aw, 1, &g_t2_tool_arr);
    if (ok_w || ok_t) {
        g_applied = 1;
        if (g_mprintf) {
            g_mprintf("[T2Wheel] Applied Thief II wheels (weapons=%u, tools=%u).\n", w_count, t_count);
        }
    }
}

static void restore_t1_wheels(void) {
    if (!g_applied || !g_weapon_wheel_defs || !g_tool_wheel_defs || !g_action_wheel_ptr) {
        return;
    }
    uint8_t* aw = *g_action_wheel_ptr;
    if (aw) {
        replace_wheel(aw, 0, g_weapon_wheel_defs);
        replace_wheel(aw, 1, g_tool_wheel_defs);
        if (g_mprintf) {
            g_mprintf("[T2Wheel] Restored Thief I wheels.\n");
        }
    }
    g_applied = 0;
}

/* ============================================================================
 * Minimal dummy IScript class + IScriptModule
 * ============================================================================ */

typedef struct T2WheelScriptObj {
    IScript  iface;
    uint32_t ref_count;
} T2WheelScriptObj;

static int32_t scr_qi(IScript* self, const DarkGuid* riid, void** ppv) {
    if (!ppv) {
        return DARK_E_NOINTERFACE;
    }
    *ppv = 0;
    if (guid_equal(riid, &DARK_IID_IScript) || guid_equal(riid, &DARK_IID_IUnknown)) {
        *ppv = self;
        self->vtbl->AddRef(self);
        return DARK_S_OK;
    }
    return DARK_E_NOINTERFACE;
}

static uint32_t scr_addref(IScript* self) {
    return ++((T2WheelScriptObj*)self)->ref_count;
}

static uint32_t scr_release(IScript* self) {
    T2WheelScriptObj* obj = (T2WheelScriptObj*)self;
    if (obj->ref_count > 1) {
        return --obj->ref_count;
    }
    return 1;
}

static const char* scr_get_class_name(IScript* self) {
    (void)self;
    return "T2WheelModule";
}

static int32_t scr_receive_message(IScript* self, sScrMsg* msg, sMultiParm* reply, int32_t trace) {
    (void)self;
    (void)msg;
    (void)trace;
    if (reply) {
        reply->val.raw = 0;
        reply->type = kMT_Undef;
        reply->pad = 0;
    }
    return 0;
}

static void* scr_scalar_dtor(IScript* self, int32_t flags) {
    (void)flags;
    return self;
}

static void scr_noop(IScript* self) {
    (void)self;
}

static const IScriptVtbl g_script_vtbl = {
    scr_qi,
    scr_addref,
    scr_release,
    scr_get_class_name,
    scr_receive_message,
    scr_scalar_dtor,
    scr_noop,
    scr_noop,
    scr_noop,
    scr_noop,
    scr_noop,
    scr_noop,
    scr_noop
};

static T2WheelScriptObj g_dummy_script = { { &g_script_vtbl }, 1 };

static IScript* t2wheel_factory(const char* pszName, int32_t iObjId) {
    (void)pszName;
    (void)iObjId;
    g_dummy_script.iface.vtbl->AddRef(&g_dummy_script.iface);
    return &g_dummy_script.iface;
}

static sScrClassDesc g_classes[] = {
    {
        "t2wheel",
        "T2WheelModule",
        "RootScript",
        t2wheel_factory
    }
};

enum {
    CLASS_COUNT = (int)(sizeof(g_classes) / sizeof(g_classes[0]))
};

typedef struct T2WheelModule {
    IScriptModule iface;
    uint32_t      ref_count;
} T2WheelModule;

static int32_t mod_qi(IScriptModule* self, const DarkGuid* riid, void** ppv) {
    if (!ppv) {
        return DARK_E_NOINTERFACE;
    }
    *ppv = 0;
    if (guid_equal(riid, &DARK_IID_IScriptModule) || guid_equal(riid, &DARK_IID_IUnknown)) {
        *ppv = self;
        self->vtbl->AddRef(self);
        return DARK_S_OK;
    }
    return DARK_E_NOINTERFACE;
}

static uint32_t mod_addref(IScriptModule* self) {
    return ++((T2WheelModule*)self)->ref_count;
}

static uint32_t mod_release(IScriptModule* self) {
    T2WheelModule* mod = (T2WheelModule*)self;
    if (mod->ref_count > 1) {
        return --mod->ref_count;
    }
    return 1;
}

static const char* mod_get_name(IScriptModule* self) {
    (void)self;
    return g_module_name;
}

static const sScrClassDesc* mod_get_first_class(IScriptModule* self, uint64_t* iter) {
    (void)self;
    if (!iter || CLASS_COUNT <= 0) {
        return 0;
    }
    *iter = 0;
    return &g_classes[0];
}

static const sScrClassDesc* mod_get_next_class(IScriptModule* self, uint64_t* iter) {
    (void)self;
    if (!iter) {
        return 0;
    }
    (*iter)++;
    if ((int64_t)(*iter) < CLASS_COUNT) {
        return &g_classes[*iter];
    }
    return 0;
}

static void mod_end_class_iter(IScriptModule* self, uint64_t* iter) {
    (void)self;
    (void)iter;
}

static void* mod_scalar_dtor(IScriptModule* self, int32_t flags) {
    (void)flags;
    return self;
}

static void mod_on_final_release(IScriptModule* self) {
    (void)self;
}

static const IScriptModuleVtbl g_mod_vtbl = {
    mod_qi,
    mod_addref,
    mod_release,
    mod_get_name,
    mod_get_first_class,
    mod_get_next_class,
    mod_end_class_iter,
    mod_scalar_dtor,
    mod_on_final_release
};

static T2WheelModule g_module = { { &g_mod_vtbl }, 1 };

/* ============================================================================
 * DLL & OSM entry points
 * ============================================================================ */

int DllMain(void* hinst, uint32_t reason, void* reserved) {
    (void)hinst;
    /* DLL_PROCESS_DETACH == 0; reserved == NULL means dynamic FreeLibrary */
    if (reason == 0u && reserved == 0) {
        restore_t1_wheels();
    }
    return 1;
}

__declspec(dllexport) int ScriptModuleInit(
    const char* pszName,
    void* pScriptMan,
    MPrintfFn pfnMPrintf,
    void* pMalloc,
    IScriptModule** ppModule
) {
    (void)pMalloc;

    g_mprintf    = pfnMPrintf;
    g_script_man = (IScriptMan*)pScriptMan;

    if (pszName && pszName[0] != '\0') {
        size_t i = 0;
        for (; i + 1 < sizeof(g_module_name) && pszName[i] != '\0'; ++i) {
            g_module_name[i] = pszName[i];
        }
        g_module_name[i] = '\0';
        g_classes[0].pszModule = g_module_name;
    }

    if (resolve_engine_symbols(g_script_man)) {
        apply_t2_wheels();
    }

    if (ppModule) {
        g_module.iface.vtbl->AddRef(&g_module.iface);
        *ppModule = &g_module.iface;
    }
    return 1;
}

__declspec(dllexport) int ScriptModuleTerm(void) {
    restore_t1_wheels();
    g_script_man = 0;
    g_mprintf    = 0;
    return 1;
}
