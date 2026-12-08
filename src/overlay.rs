pub struct OverlayFile {
    pub kpf_path: &'static str,
    pub bytes: &'static [u8],
}

pub static OVERLAY_SCRIPTS: &[OverlayFile] = &[
    OverlayFile { kpf_path: "sq_scripts/T2_DiffFix.nut", bytes: include_bytes!("../assets/sq_scripts/T2_DiffFix.nut") },
    OverlayFile { kpf_path: "sq_scripts/T2_Fixes.nut", bytes: include_bytes!("../assets/sq_scripts/T2_Fixes.nut") },
    OverlayFile { kpf_path: "sq_scripts/T2_Gen.nut", bytes: include_bytes!("../assets/sq_scripts/T2_Gen.nut") },
    OverlayFile { kpf_path: "sq_scripts/T2_MissCommon.nut", bytes: include_bytes!("../assets/sq_scripts/T2_MissCommon.nut") },
    OverlayFile { kpf_path: "sq_scripts/T2_Miss01_06.nut", bytes: include_bytes!("../assets/sq_scripts/T2_Miss01_06.nut") },
    OverlayFile { kpf_path: "sq_scripts/T2_Miss07_09.nut", bytes: include_bytes!("../assets/sq_scripts/T2_Miss07_09.nut") },
    OverlayFile { kpf_path: "sq_scripts/T2_Miss10_15.nut", bytes: include_bytes!("../assets/sq_scripts/T2_Miss10_15.nut") },
    OverlayFile { kpf_path: "sq_scripts/T2_Miss16.nut", bytes: include_bytes!("../assets/sq_scripts/T2_Miss16.nut") },
];

pub static OVERLAY_DMLS: &[OverlayFile] = &[
    OverlayFile { kpf_path: "dbmods/99_t2_water_fix.dml", bytes: include_bytes!("../assets/dbmods/99_t2_water_fix.dml") },
    OverlayFile { kpf_path: "dbmods/99_t2_traps_fix.dml", bytes: include_bytes!("../assets/dbmods/99_t2_traps_fix.dml") },
    OverlayFile { kpf_path: "dbmods/99_t2_compat_fix.dml", bytes: include_bytes!("../assets/dbmods/99_t2_compat_fix.dml") },
    OverlayFile { kpf_path: "dbmods/miss1.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss1.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss1.mis/95_undo_t1_ach.dml", bytes: include_bytes!("../assets/dbmods/miss1.mis/95_undo_t1_ach.dml") },
    OverlayFile { kpf_path: "dbmods/miss2.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss2.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss4.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss4.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss5.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss5.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss6.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss6.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss6.mis/96_t2_eaves_rooms.dml", bytes: include_bytes!("../assets/dbmods/miss6.mis/96_t2_eaves_rooms.dml") },
    OverlayFile { kpf_path: "dbmods/miss7.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss7.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss8.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss8.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss9.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss9.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss10.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss10.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss10.mis/95_undo_t1_ach.dml", bytes: include_bytes!("../assets/dbmods/miss10.mis/95_undo_t1_ach.dml") },
    OverlayFile { kpf_path: "dbmods/miss10.mis/96_t2_water_opacity.dml", bytes: include_bytes!("../assets/dbmods/miss10.mis/96_t2_water_opacity.dml") },
    OverlayFile { kpf_path: "dbmods/miss11.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss11.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss11.mis/96_t2_sky_fix.dml", bytes: include_bytes!("../assets/dbmods/miss11.mis/96_t2_sky_fix.dml") },
    OverlayFile { kpf_path: "dbmods/miss12.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss12.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss13.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss13.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss14.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss14.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss15.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss15.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss16.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss16.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss16.mis/95_undo_t1_ach.dml", bytes: include_bytes!("../assets/dbmods/miss16.mis/95_undo_t1_ach.dml") },
];

pub static OVERLAY_MATERIALS: &[OverlayFile] = &[
    OverlayFile { kpf_path: "fam/WATERHW/blin.mtl", bytes: include_bytes!("../assets/fam/WATERHW/blin.mtl") },
    OverlayFile { kpf_path: "fam/WATERHW/blout.mtl", bytes: include_bytes!("../assets/fam/WATERHW/blout.mtl") },
];

pub static OVERLAY_META: &[OverlayFile] = &[
    OverlayFile { kpf_path: "fm.cfg", bytes: include_bytes!("../assets/meta/fm.cfg") },
    OverlayFile { kpf_path: "campaigninfo.json", bytes: include_bytes!("../assets/meta/campaigninfo.json") },
];

pub static STOCK_DARK_GAM_DML: &[u8] = include_bytes!("../assets/meta/stock_dark.gam.dml");
