#ifndef DARK_X64_H
#define DARK_X64_H

#include <stddef.h>
#include <stdint.h>

#if defined(_MSC_VER) || defined(__clang__)
#define DARK_STDCALL
#endif

typedef struct DarkGuid {
    uint32_t data1;
    uint16_t data2;
    uint16_t data3;
    uint8_t  data4[8];
} DarkGuid;

/* Verified against Thief1Remastered.exe and gen-windows-x86_64.dll */
static const DarkGuid DARK_IID_IUnknown = {
    0x00000000u, 0x0000u, 0x0000u, {0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46}
};
static const DarkGuid DARK_IID_IScript = {
    0xd00000d0u, 0x7b50u, 0x129fu, {0x83, 0x48, 0x00, 0xaa, 0x00, 0xa8, 0x2b, 0x51}
};
static const DarkGuid DARK_IID_IScriptModule = {
    0xd40000d4u, 0x7b54u, 0x12a3u, {0x83, 0x48, 0x00, 0xaa, 0x00, 0xa8, 0x2b, 0x51}
};
static const DarkGuid DARK_IID_IQuestScriptService = {
    0x53000152u, 0x7bd2u, 0x1321u, {0x83, 0x48, 0x00, 0xaa, 0x00, 0xa8, 0x2b, 0x51}
};
static const DarkGuid DARK_IID_IDarkUIScriptService = {
    0x9f00019fu, 0x7c1fu, 0x136eu, {0x83, 0x48, 0x00, 0xaa, 0x00, 0xa8, 0x2b, 0x51}
};

enum {
    DARK_S_OK          = 0,
    DARK_E_NOINTERFACE = (int32_t)0x80004002u
};

typedef enum eMultiParmType {
    kMT_Undef  = 0,
    kMT_Int    = 1,
    kMT_Float  = 2,
    kMT_String = 3,
    kMT_Vector = 4
} eMultiParmType;

typedef struct sMultiParm {
    union {
        int32_t     i;
        float       f;
        const char* s;
        void*       p;
        uint64_t    raw;
    } val;
    uint32_t type;
    uint32_t pad;
} sMultiParm;

_Static_assert(sizeof(sMultiParm) == 16, "sMultiParm must be 16 bytes on Win64");

typedef struct sScrMsg {
    const void* vtbl;
    uint32_t    ref_count;
    uint32_t    reserved0;
    uint64_t    reserved1;
    int32_t     from;
    int32_t     to;
    const char* message;
    int32_t     time;
    int32_t     flags;
    sMultiParm  data;
    sMultiParm  data2;
    sMultiParm  data3;
} sScrMsg;

_Static_assert(offsetof(sScrMsg, from) == 0x18, "sScrMsg.from must be at +0x18");
_Static_assert(offsetof(sScrMsg, to) == 0x1c, "sScrMsg.to must be at +0x1c");
_Static_assert(offsetof(sScrMsg, message) == 0x20, "sScrMsg.message must be at +0x20");
_Static_assert(offsetof(sScrMsg, time) == 0x28, "sScrMsg.time must be at +0x28");
_Static_assert(offsetof(sScrMsg, flags) == 0x2c, "sScrMsg.flags must be at +0x2c");
_Static_assert(offsetof(sScrMsg, data) == 0x30, "sScrMsg.data must be at +0x30");
_Static_assert(offsetof(sScrMsg, data2) == 0x40, "sScrMsg.data2 must be at +0x40");
_Static_assert(offsetof(sScrMsg, data3) == 0x50, "sScrMsg.data3 must be at +0x50");

typedef struct IScript IScript;
typedef struct IScriptModule IScriptModule;

typedef struct sScrClassDesc {
    const char* pszModule;
    const char* pszClass;
    const char* pszBaseClass;
    IScript* (*pfnFactory)(const char* pszName, int32_t iObjId);
} sScrClassDesc;

_Static_assert(sizeof(sScrClassDesc) == 32, "sScrClassDesc must be 32 bytes on Win64");

typedef struct IScriptVtbl {
    int32_t     (*QueryInterface)(IScript* self, const DarkGuid* riid, void** ppv);
    uint32_t    (*AddRef)(IScript* self);
    uint32_t    (*Release)(IScript* self);
    const char* (*GetClassName)(IScript* self);
    int32_t     (*ReceiveMessage)(IScript* self, sScrMsg* msg, sMultiParm* reply, int32_t trace);
    void*       (*ScalarDtor)(IScript* self, int32_t flags);
    void        (*OnFinalRelease)(IScript* self);
    void        (*Reserved7)(IScript* self);
    void        (*Reserved8)(IScript* self);
    void        (*Reserved9)(IScript* self);
    void        (*Reserved10)(IScript* self);
    void        (*Reserved11)(IScript* self);
    void        (*Reserved12)(IScript* self);
} IScriptVtbl;

struct IScript {
    const IScriptVtbl* vtbl;
};

typedef struct IScriptModuleVtbl {
    int32_t              (*QueryInterface)(IScriptModule* self, const DarkGuid* riid, void** ppv);
    uint32_t             (*AddRef)(IScriptModule* self);
    uint32_t             (*Release)(IScriptModule* self);
    const char*          (*GetName)(IScriptModule* self);
    const sScrClassDesc* (*GetFirstClass)(IScriptModule* self, uint64_t* iter);
    const sScrClassDesc* (*GetNextClass)(IScriptModule* self, uint64_t* iter);
    void                 (*EndClassIter)(IScriptModule* self, uint64_t* iter);
    void*                (*ScalarDtor)(IScriptModule* self, int32_t flags);
    void                 (*OnFinalRelease)(IScriptModule* self);
} IScriptModuleVtbl;

struct IScriptModule {
    const IScriptModuleVtbl* vtbl;
};

typedef struct IScriptMan IScriptMan;
typedef struct IScriptManVtbl {
    void* slot0;
    void* slot1;
    void* slot2;
    void* slot3;
    void* slot4;
    void* slot5;
    void* slot6;
    void* slot7;
    void* slot8;
    void* slot9;
    void* slot10;
    void* slot11;
    void* (*GetService)(IScriptMan* self, const DarkGuid* riid);
} IScriptManVtbl;

struct IScriptMan {
    const IScriptManVtbl* vtbl;
};

_Static_assert(offsetof(IScriptManVtbl, GetService) == 0x60, "IScriptMan::GetService must be slot 12 (+0x60)");

typedef struct IQuestSrv IQuestSrv;
typedef struct IQuestSrvVtbl {
    int32_t  (*QueryInterface)(IQuestSrv* self, const DarkGuid* riid, void** ppv);
    uint32_t (*AddRef)(IQuestSrv* self);
    uint32_t (*Release)(IQuestSrv* self);
    void*    slot3;
    void*    slot4;
    void*    slot5;
    void*    slot6;
    int32_t  (*Set)(IQuestSrv* self, const char* name, int32_t value, int32_t type);
} IQuestSrvVtbl;

struct IQuestSrv {
    const IQuestSrvVtbl* vtbl;
};

_Static_assert(offsetof(IQuestSrvVtbl, Set) == 0x38, "IQuestSrv::Set must be slot 7 (+0x38)");

typedef struct IDarkUISrv IDarkUISrv;
typedef struct IDarkUISrvVtbl {
    int32_t  (*QueryInterface)(IDarkUISrv* self, const DarkGuid* riid, void** ppv);
    uint32_t (*AddRef)(IDarkUISrv* self);
    uint32_t (*Release)(IDarkUISrv* self);
    void*    slot3;
    void*    slot4;
    int32_t  (*TextMessage)(IDarkUISrv* self, const char* text, uint32_t color, int32_t time);
} IDarkUISrvVtbl;

struct IDarkUISrv {
    const IDarkUISrvVtbl* vtbl;
};

_Static_assert(offsetof(IDarkUISrvVtbl, TextMessage) == 0x28, "IDarkUISrv::TextMessage must be slot 5 (+0x28)");

typedef int (*MPrintfFn)(const char* fmt, ...);

#endif
