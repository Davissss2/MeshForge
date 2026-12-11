// Composable AAA Anime VFX Block Library (`fx_anime <template> [prefix] [c1=#...] [c2=#...] [scale=1] [t_start=0] [t_fire=0.42] [parent=@r6:RightHand] [tex_ribbon=...] [tex_ring=...]`)
// Expands 1 line into 6-10 coordinated Sakuga layers with clean t=0 gating (zero leaked_at_t0),
// real easings, cam_fov punch, hitstop, impact_frame, and sfx markers!

use super::SceneEngine;

impl SceneEngine {
    pub(super) fn cmd_fx_anime(&mut self, args: &[String]) -> Result<(), String> {
        let tpl = args.first()
            .ok_or("usage: fx_anime charge_orb|mach_beam|domain_horizon|spatial_tear|black_flash|slash_combo|hollow_purple|awakening_aura [prefix] [c1=#...] [c2=#...] [scale=1] [t_start=0] [t_fire=0.42] [parent=@r6:RightHand] [tex_ribbon=...] [tex_ring=...]")?
            .to_lowercase();

        let mut prefix = format!("fx_{}", tpl);
        let mut c1 = match tpl.as_str() {
            "mach_beam" => "#ff1e3c",
            "domain_horizon" => "#6a2cff",
            "spatial_tear" => "#00b4ff",
            "black_flash" => "#ff1233",
            "slash_combo" => "#38e8ff",
            "hollow_purple" => "#a833ff",
            "awakening_aura" => "#ffd43b",
            _ => "#ff2a55",
        }.to_string();
        let mut c2 = match tpl.as_str() {
            "domain_horizon" => "#00e5ff",
            "spatial_tear" => "#0a0814",
            "black_flash" => "#08060c",
            "slash_combo" => "#ffffff",
            "hollow_purple" => "#00b4ff",
            "awakening_aura" => "#ff6b00",
            _ => "#0b0812",
        }.to_string();
        let mut scale = 1.0f32;
        let mut t_start = 0.0f32;
        let mut t_fire = 0.42f32;
        let mut t_end = 0.95f32;
        let mut parent = String::new();
        let mut tex_ribbon = String::new();
        let mut tex_ring = String::new();
        let mut tex_bolt = String::new();

        for (i, tok) in args.get(1..).unwrap_or(&[]).iter().enumerate() {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "prefix" | "id" | "name" => prefix = v.to_string(),
                    "c1" | "color" | "c" => c1 = v.to_string(),
                    "c2" | "accent" => c2 = v.to_string(),
                    "scale" | "s" => if let Ok(x) = v.parse::<f32>() { scale = x.clamp(0.1, 20.0); },
                    "t_start" | "start" => if let Ok(x) = v.parse::<f32>() { t_start = x.max(0.0); },
                    "t_fire" | "fire" | "t_hit" => if let Ok(x) = v.parse::<f32>() { t_fire = x.max(0.02); },
                    "t_end" | "end" | "dur" => if let Ok(x) = v.parse::<f32>() { t_end = x.max(0.15); },
                    "parent" | "socket" | "attach" => parent = v.to_string(),
                    "tex_ribbon" => tex_ribbon = v.to_string(),
                    "tex_ring" => tex_ring = v.to_string(),
                    "tex_bolt" => tex_bolt = v.to_string(),
                    _ => {}
                }
            } else if i == 0 {
                prefix = tok.clone();
            }
        }
        let u = if self.state.units.eq_ignore_ascii_case("studs") { 3.57 * scale } else { scale };
        let par_arg = if parent.is_empty() { String::new() } else { format!(" parent={}", parent) };
        let clip_name = if self.state.timeline.active_clip.is_empty() { "main".to_string() } else { self.state.timeline.active_clip.clone() };
        let t_post = (t_fire + 0.08).min(t_end);
        let t_fade = t_end.max(t_fire + 0.25);

        // Auto-wire procedural AAA Sakuga VfxStacks whenever caller does not pass external textures!
        let mut auto_stacks = String::new();
        let trib = if tex_ribbon.is_empty() {
            auto_stacks.push_str(&format!(
                "vfx {p}_stk_rib template anime_ribbon; vfx {p}_stk_rib new dur={te:.3}; \
                 vfx {p}_stk_rib set rib_wisps c1={c1} c2={c2}; vfx {p}_stk_rib set rib_veins c1={c1}; ",
                p = prefix, te = t_fade, c1 = c1, c2 = c2
            ));
            format!(" tex={}_stk_rib", prefix)
        } else {
            format!(" texture={}", tex_ribbon)
        };
        let trib_dark = if tex_ribbon.is_empty() {
            auto_stacks.push_str(&format!(
                "vfx {p}_stk_ink template anime_smoke; vfx {p}_stk_ink new dur={te:.3}; \
                 vfx {p}_stk_ink set smoke_body c1={c2} c2={c1}; ",
                p = prefix, te = t_fade, c1 = c1, c2 = c2
            ));
            format!(" tex={}_stk_ink", prefix)
        } else {
            format!(" texture={}", tex_ribbon)
        };
        let tring = if tex_ring.is_empty() {
            auto_stacks.push_str(&format!(
                "vfx {p}_stk_ring template anime_ring; vfx {p}_stk_ring new dur={te:.3}; \
                 vfx {p}_stk_ring set ring_edge c1={c1} c2=#ffffff; vfx {p}_stk_ring set ring_sparks c1={c1}; ",
                p = prefix, te = t_fade, c1 = c1
            ));
            format!(" tex={}_stk_ring", prefix)
        } else {
            format!(" texture={}", tex_ring)
        };
        let tbolt = if tex_bolt.is_empty() {
            if matches!(tpl.as_str(), "spatial_tear" | "black_flash" | "hollow_purple" | "awakening_aura") {
                auto_stacks.push_str(&format!(
                    "vfx {p}_stk_bolt template anime_bolt; vfx {p}_stk_bolt new dur={te:.3}; \
                     vfx {p}_stk_bolt set bolt_core c1={c1} c2=#ffffff; vfx {p}_stk_bolt set bolt_arc c1={c1}; ",
                    p = prefix, te = t_fade, c1 = c1
                ));
                format!(" tex={}_stk_bolt", prefix)
            } else {
                String::new()
            }
        } else {
            format!(" texture={}", tex_bolt)
        };
        let tslash = if matches!(tpl.as_str(), "black_flash" | "slash_combo") {
            auto_stacks.push_str(&format!(
                "vfx {p}_stk_slash template anime_slash; vfx {p}_stk_slash new dur={te:.3}; \
                 vfx {p}_stk_slash set slash_blade c1={c1} c2=#ffffff; vfx {p}_stk_slash set slash_wisps c1={c1}; ",
                p = prefix, te = t_fade, c1 = c1
            ));
            format!(" tex={}_stk_slash", prefix)
        } else {
            String::new()
        };
        let tdome = if tpl == "domain_horizon" {
            auto_stacks.push_str(&format!(
                "vfx {p}_stk_dome template anime_dome; vfx {p}_stk_dome new dur={te:.3}; \
                 vfx {p}_stk_dome set dome_cracks c1={c1} c2={c2}; vfx {p}_stk_dome set dome_plasma c1={c1} c2={c2}; ",
                p = prefix, te = t_fade, c1 = c1, c2 = c2
            ));
            format!(" tex={}_stk_dome", prefix)
        } else {
            String::new()
        };

        let script = match tpl.as_str() {
            "charge_orb" => format!(
                "vfx_orb {p}_core r={r_orb:.3} halo=1.36 @0,0,{fwd:.3} color={c1} ei=1.8 o=0.82{par};\
                 vfx_ribbon {p}_rib1 r={r_rib:.3} w0={w_rib:.3} taper=0.12 orbit_speed=5.5 @0,0,{fwd:.3} color={c1} ei=1.4 o=0.68 blend=additive{par}{trib};\
                 vfx_ribbon {p}_rib2 r={r_rib2:.3} w0={w_rib:.3} taper=0.14 orbit_speed=-4.8 @0,0,{fwd:.3} color={c2} blend=alpha{par}{trib_dark};\
                 vfx_ring {p}_pulse expand_from={r_e0:.3} expand_to={r_e1:.3} @0,0,{fwd:.3} color={c1} ei=1.5 o=0.72{par}{tring};\
                 vfx_burst {p}_sparks count=24 speed={spd:.2} spread=60 @0,0,{fwd:.3} velocity_parallel=true color={c1} ei=1.5 o=0.75{par};\
                 group @{p}_charge {p}_core {p}_rib1 {p}_rib2;\
                 key @{p}_charge opacity {ts:.3} 0.85 ease=quad_in; key @{p}_charge opacity {te:.3} 0 ease=quad_in;\
                 key {p}_core scale {ts:.3} 0.25,0.25,0.25 ease=quad_in;\
                 key {p}_core scale {tf:.3} 1.25,1.25,1.25 ease=back_out;\
                 key {p}_core intensity {ts:.3} 1.1 ease=quad_in;\
                 key {p}_core intensity {tf:.3} 2.8 ease=expo_out;\
                 key {p}_pulse opacity 0 0 ease=step; key {p}_pulse opacity {tf:.3} 0.78 ease=expo_out; key {p}_pulse opacity {te:.3} 0 ease=quad_in;\
                 key {p}_sparks opacity 0 0 ease=step; key {p}_sparks opacity {tf:.3} 0.85 ease=step; key {p}_sparks opacity {te:.3} 0 ease=quad_in;\
                 cam_fov {ts:.3} 70 0.08 ease=quad_in; cam_fov {tf:.3} 62 0.10 ease=expo_out; cam_fov {te:.3} 70 0.15 ease=quad_out;\
                 sfx {ts:.3} {p}_charge; sfx {tf:.3} {p}_peak",
                p=prefix, c1=c1, c2=c2, par=par_arg, trib=trib, trib_dark=trib_dark, tring=tring,
                fwd=0.58*u, r_orb=0.15*u, r_rib=0.40*u, r_rib2=0.32*u, w_rib=0.11*u, r_e0=0.16*u, r_e1=1.25*u, spd=4.4*u,
                ts=t_start, tf=t_fire, te=t_fade,
            ),
            "mach_beam" => format!(
                "vfx_orb {p}_core r={r_orb:.3} halo=1.35 @0,0,{fwd:.3} color={c1} ei=1.7 o=0.82{par};\
                 vfx_ribbon {p}_rib1 r={r_rib:.3} w0={w_rib:.3} taper=0.12 orbit_speed=6.2 @0,0,{fwd:.3} color={c1} ei=1.3 o=0.65 blend=additive{par}{trib};\
                 vfx_ribbon {p}_rib2 r={r_rib2:.3} w0={w_rib:.3} taper=0.15 orbit_speed=-5.4 @0,0,{fwd:.3} color={c2} blend=alpha{par}{trib_dark};\
                 vfx_beam {p}_beam a0=0,0,{fwd:.3} a1=0,0,{blen:.3} w0={bw:.3} w1={bw1:.3} tex_speed=3.5 color={c1} ei=1.9 o=0.88 blend=additive{par}{trib};\
                 vfx_vortex_cone {p}_mach r0={mc0:.3} r1={mc1:.3} h={mch:.3} @0,0,{fwd2:.3} uv_scroll=3.2 color={c2} o=0.72 blend=alpha{par}{trib_dark};\
                 vfx_ring {p}_shock expand_from={s0:.3} expand_to={s1:.3} @0,0,{fwd2:.3} tilt=90,0,0 color={c1} ei=1.5 o=0.75{par}{tring};\
                 vfx_burst {p}_burst count=32 speed={spd:.2} spread=42 @0,0,{fwd2:.3} velocity_parallel=true color={c1} ei=1.5 o=0.75{par};\
                 vfx_ground_crack {p}_crack r={cr:.3} @0,0,{fwd3:.3} color={c1} ei=1.4 o=0.78;\
                 group @{p}_charge {p}_core {p}_rib1 {p}_rib2;\
                 key @{p}_charge opacity {ts:.3} 0.82 ease=quad_in; key @{p}_charge opacity {tf:.3} 0.95 ease=expo_out; key @{p}_charge opacity {te:.3} 0 ease=quad_in;\
                 group @{p}_fire {p}_beam {p}_mach {p}_shock {p}_burst {p}_crack;\
                 key @{p}_fire opacity 0 0 ease=step; key @{p}_fire opacity {tf:.3} 0.92 ease=expo_out; key @{p}_fire opacity {te:.3} 0 ease=quad_in;\
                 key {p}_beam width {tf:.3} {bw:.3} ease=back_out; key {p}_beam width {te:.3} {bw_end:.3} ease=quad_in;\
                 cam_fov {ts:.3} 70 0.08 ease=quad_in; cam_fov {tf:.3} 58 0.07 ease=expo_out; cam_fov {tp:.3} 82 0.14 ease=back_out; cam_fov {te:.3} 70 0.16 ease=quad_out;\
                 event {cl} {tf:.3} impact_frame #ffffff,0.065; event {cl} {tf:.3} cam_shake 0.45,0.28;\
                 hitstop {cl} {tf:.3} 0.06 scale=0.05;\
                 sfx {ts:.3} {p}_charge; sfx {tf:.3} {p}_fire",
                p=prefix, c1=c1, c2=c2, par=par_arg, trib=trib, trib_dark=trib_dark, tring=tring, cl=clip_name,
                fwd=0.62*u, fwd2=1.15*u, fwd3=1.8*u, r_orb=0.16*u, r_rib=0.42*u, r_rib2=0.34*u, w_rib=0.12*u,
                blen=4.6*u, bw=0.44*u, bw1=0.18*u, bw_end=0.04*u,
                mc0=0.16*u, mc1=0.95*u, mch=1.85*u, s0=0.22*u, s1=1.95*u, spd=6.4*u, cr=1.8*u,
                ts=t_start, tf=t_fire, tp=t_post, te=t_fade,
            ),
            "domain_horizon" => format!(
                "vfx_dome {p}_dome r={rd:.3} uv_scroll=0.5 color={c1} o=0.28 blend=alpha{tdome};\
                 vfx_ring {p}_horizon expand_from={h0:.3} expand_to={h1:.3} color={c2} ei=1.6 o=0.78{tring};\
                 vfx_ribbon {p}_orbit1 r={ro1:.3} w0={wr:.3} taper=0.12 orbit_speed=3.5 @0,{oy:.3},0 color={c2} ei=1.4 o=0.65 blend=additive{trib};\
                 vfx_ribbon {p}_orbit2 r={ro2:.3} w0={wr:.3} taper=0.12 orbit_speed=-3.0 @0,{oy:.3},0 color={c1} o=0.55 blend=alpha{trib_dark};\
                 vfx_ground_crack {p}_crack r={cr:.3} color={c2} ei=1.4 o=0.72;\
                 vfx_burst {p}_motes count=28 speed={spd:.2} spread=85 @0,{oy:.3},0 velocity_parallel=true color={c2} ei=1.4 o=0.68;\
                 group @{p}_open {p}_dome {p}_horizon {p}_orbit1 {p}_orbit2 {p}_crack {p}_motes;\
                 key @{p}_open opacity 0 0 ease=step; key @{p}_open opacity {tf:.3} 0.85 ease=expo_out; key @{p}_open opacity {te:.3} 0 ease=quad_in;\
                 key {p}_dome scale {tf:.3} 0.25,0.25,0.25 ease=expo_out; key {p}_dome scale {te:.3} 1.25,1.25,1.25 ease=expo_out;\
                 cam_fov {tf:.3} 86 0.18 ease=expo_out; cam_fov {te:.3} 70 0.20 ease=quad_out;\
                 event {cl} {tf:.3} impact_frame #ffffff,0.07; hitstop {cl} {tf:.3} 0.06 scale=0.05;\
                 sfx {ts:.3} {p}_handsign; sfx {tf:.3} {p}_expand",
                p=prefix, c1=c1, c2=c2, trib=trib, trib_dark=trib_dark, tring=tring, tdome=tdome, cl=clip_name,
                rd=3.2*u, oy=0.18*u, h0=0.45*u, h1=3.6*u, ro1=1.35*u, ro2=1.75*u, wr=0.16*u, cr=2.4*u, spd=3.4*u,
                ts=t_start, tf=t_fire, te=t_fade,
            ),
            "spatial_tear" => format!(
                "vfx_beam {p}_ink a0=0,0,{fwd:.3} a1=0,0,{blen:.3} curve0={cv:.3} curve1=-{cv:.3} w0={bw:.3} w1={bw1:.3} color={c2} o=0.88 blend=alpha{par}{trib_dark};\
                 vfx_lightning {p}_arc a0=0,0,{fwd:.3} a1=0,0,{blen:.3} w0={lw:.3} jag={jag:.3} branches=4 flicker=20 color={c1} ei=1.8 o=0.88{par}{tbolt};\
                 vfx_ribbon {p}_pull r={rp:.3} w0={wr:.3} taper=0.10 orbit_speed=7.0 @0,0,{fwd:.3} color={c1} ei=1.4 o=0.68 blend=additive{par}{trib};\
                 vfx_ring {p}_warp expand_from={w0:.3} expand_to={w1:.3} @0,0,{fwd2:.3} color={c1} ei=1.4 o=0.72{par}{tring};\
                 vfx_burst {p}_shards count=26 speed={spd:.2} spread=55 @0,0,{fwd2:.3} velocity_parallel=true color={c1} ei=1.4 o=0.72{par};\
                 group @{p}_tear {p}_ink {p}_arc {p}_pull {p}_warp {p}_shards;\
                 key @{p}_tear opacity 0 0 ease=step; key @{p}_tear opacity {tf:.3} 0.92 ease=expo_out; key @{p}_tear opacity {te:.3} 0 ease=quad_in;\
                 event {cl} {tf:.3} impact_frame #00d8ff,0.06; hitstop {cl} {tf:.3} 0.05 scale=0.05; sfx {tf:.3} {p}_tear",
                p=prefix, c1=c1, c2=c2, par=par_arg, trib=trib, trib_dark=trib_dark, tring=tring, tbolt=tbolt, cl=clip_name,
                fwd=0.75*u, fwd2=1.45*u, blen=3.6*u, cv=0.45*u, bw=0.38*u, bw1=0.08*u, lw=0.12*u, jag=0.25*u, rp=0.55*u, wr=0.12*u, w0=0.20*u, w1=1.65*u, spd=5.2*u,
                tf=t_fire, te=t_fade,
            ),
            "black_flash" => format!(
                "vfx_orb {p}_dark r={r_orb:.3} halo=1.42 @0,0,{fwd:.3} color={c2} o=0.88 blend=alpha{par};\
                 vfx_lightning {p}_bolt1 a0=0,0,{fwd:.3} a1={bx:.3},{by:.3},{bz:.3} w0={lw:.3} jag={jag:.3} branches=4 flicker=24 color={c1} ei=1.9 o=0.90{par}{tbolt};\
                 vfx_lightning {p}_bolt2 a0=0,0,{fwd:.3} a1=-{bx:.3},-{by:.3},{bz:.3} w0={lw:.3} jag={jag:.3} branches=4 flicker=24 color={c1} ei=1.8 o=0.85{par}{tbolt};\
                 vfx_mesh_slash {p}_ring_slash r={rs:.3} w={ws:.3} arc=220 @0,0,{fwd:.3} color={c1} ei=1.5 o=0.72 blend=additive{par}{tslash};\
                 vfx_debris {p}_debris count=12 r={rd:.3} speed={dspd:.2} size={dsz:.3} @0,0,{fwd2:.3} color=#2a2630;\
                 vfx_ground_crack {p}_crack r={cr:.3} @0,0,{fwd2:.3} color={c1} ei=1.5 o=0.75;\
                 vfx_burst {p}_sparks count=36 speed={spd:.2} spread=70 @0,0,{fwd:.3} velocity_parallel=true color={c1} ei=1.6 o=0.80{par};\
                 group @{p}_hit {p}_dark {p}_bolt1 {p}_bolt2 {p}_ring_slash {p}_debris {p}_crack {p}_sparks;\
                 key @{p}_hit opacity 0 0 ease=step; key @{p}_hit opacity {tf:.3} 0.95 ease=expo_out; key @{p}_hit opacity {te:.3} 0 ease=quad_in;\
                 cam_fov {tf:.3} 54 0.06 ease=expo_out; cam_fov {tp:.3} 80 0.14 ease=back_out; cam_fov {te:.3} 70 0.16 ease=quad_out;\
                 event {cl} {tf:.3} impact_frame #ffffff,0.075; event {cl} {tf:.3} cam_shake 0.65,0.32;\
                 hitstop {cl} {tf:.3} 0.08 scale=0.04; sfx {tf:.3} {p}_black_flash",
                p=prefix, c1=c1, c2=c2, par=par_arg, tbolt=tbolt, tslash=tslash, cl=clip_name,
                fwd=0.85*u, fwd2=1.25*u, r_orb=0.26*u, bx=1.25*u, by=0.70*u, bz=2.15*u, lw=0.13*u, jag=0.28*u, rs=1.15*u, ws=0.34*u,
                rd=0.55*u, dspd=4.4*u, dsz=0.14*u, cr=2.0*u, spd=7.2*u,
                tf=t_fire, tp=t_post, te=t_fade,
            ),
            "slash_combo" => format!(
                "vfx_mesh_slash {p}_arc1 r={rs:.3} w={ws:.3} arc=185 @0,0,{fwd:.3} color={c1} ei=1.7 o=0.85 blend=additive rot=18,0,-22{par}{tslash};\
                 vfx_mesh_slash {p}_arc2 r={rs2:.3} w={ws:.3} arc=170 @0,0,{fwd:.3} color={c2} ei=1.3 o=0.65 blend=alpha rot=-16,0,26{par}{trib_dark};\
                 vfx_ring {p}_wave expand_from={w0:.3} expand_to={w1:.3} @0,0,{fwd2:.3} color={c1} ei=1.5 o=0.72{tring};\
                 vfx_burst {p}_sparks count=26 speed={spd:.2} spread=58 @0,0,{fwd:.3} velocity_parallel=true color={c1} ei=1.6 o=0.78{par};\
                 group @{p}_cut {p}_arc1 {p}_arc2 {p}_wave {p}_sparks;\
                 key @{p}_cut opacity 0 0 ease=step; key @{p}_cut opacity {tf:.3} 0.95 ease=expo_out; key @{p}_cut opacity {te:.3} 0 ease=quad_in;\
                 key {p}_arc1 rot {tf:.3} 18,-45,-22 ease=expo_out; key {p}_arc1 rot {te:.3} 18,95,-22 ease=expo_out;\
                 event {cl} {tf:.3} impact_frame #ffffff,0.055; hitstop {cl} {tf:.3} 0.05 scale=0.05; sfx {tf:.3} {p}_slash",
                p=prefix, c1=c1, c2=c2, par=par_arg, trib_dark=trib_dark, tring=tring, tslash=tslash, cl=clip_name,
                fwd=0.78*u, fwd2=1.10*u, rs=1.18*u, rs2=0.98*u, ws=0.34*u, w0=0.25*u, w1=1.85*u, spd=5.2*u,
                tf=t_fire, te=t_fade,
            ),
            "hollow_purple" => format!(
                "vfx_orb {p}_red r={r_sub:.3} halo=1.35 @-{sep:.3},0,{fwd:.3} color=#ff1e42 ei=1.8 o=0.86{par};\
                 vfx_orb {p}_blue r={r_sub:.3} halo=1.35 @{sep:.3},0,{fwd:.3} color={c2} ei=1.8 o=0.86{par};\
                 vfx_orb {p}_purple r={r_big:.3} halo=1.42 @0,0,{fwd2:.3} color={c1} ei=2.0 o=0.92{par};\
                 vfx_beam {p}_nuke a0=0,0,{fwd2:.3} a1=0,0,{blen:.3} w0={bw:.3} w1={bw1:.3} tex_speed=4.2 color={c1} ei=1.9 o=0.90 blend=additive{par}{trib};\
                 vfx_lightning {p}_arc a0=0,0,{fwd2:.3} a1=0,0,{blen:.3} w0={lw:.3} jag={jag:.3} branches=4 flicker=22 color=#e0aaff ei=1.7 o=0.85{par}{tbolt};\
                 vfx_ring {p}_shock expand_from={s0:.3} expand_to={s1:.3} @0,0,{fwd2:.3} tilt=90,0,0 color={c1} ei=1.5 o=0.72{par}{tring};\
                 vfx_debris {p}_debris count=14 r={rd:.3} speed={dspd:.2} size={dsz:.3} @0,0,{fwd3:.3} color=#2a2634;\
                 key {p}_red pos {ts:.3} -{sep:.3},0,{fwd:.3} ease=quad_in; key {p}_red pos {tf:.3} 0,0,{fwd2:.3} ease=expo_out;\
                 key {p}_blue pos {ts:.3} {sep:.3},0,{fwd:.3} ease=quad_in; key {p}_blue pos {tf:.3} 0,0,{fwd2:.3} ease=expo_out;\
                 group @{p}_merge {p}_red {p}_blue;\
                 key @{p}_merge opacity {ts:.3} 0.90 ease=quad_in; key @{p}_merge opacity {tf:.3} 0 ease=step;\
                 group @{p}_blast {p}_purple {p}_nuke {p}_arc {p}_shock {p}_debris;\
                 key @{p}_blast opacity 0 0 ease=step; key @{p}_blast opacity {tf:.3} 0.95 ease=expo_out; key @{p}_blast opacity {te:.3} 0 ease=quad_in;\
                 cam_fov {ts:.3} 70 0.08 ease=quad_in; cam_fov {tf:.3} 52 0.07 ease=expo_out; cam_fov {tp:.3} 86 0.16 ease=back_out; cam_fov {te:.3} 70 0.20 ease=quad_out;\
                 event {cl} {tf:.3} impact_frame #ffffff,0.075; event {cl} {tf:.3} cam_shake 0.72,0.36;\
                 hitstop {cl} {tf:.3} 0.07 scale=0.04; sfx {ts:.3} {p}_converge; sfx {tf:.3} {p}_hollow_purple",
                p=prefix, c1=c1, c2=c2, par=par_arg, trib=trib, tring=tring, tbolt=tbolt, cl=clip_name,
                sep=0.58*u, fwd=0.68*u, fwd2=1.20*u, fwd3=2.0*u, r_sub=0.14*u, r_big=0.30*u,
                blen=5.4*u, bw=0.56*u, bw1=0.28*u, lw=0.13*u, jag=0.32*u, s0=0.28*u, s1=2.4*u,
                rd=0.85*u, dspd=5.2*u, dsz=0.15*u,
                ts=t_start, tf=t_fire, tp=t_post, te=t_fade,
            ),
            "awakening_aura" => format!(
                "vfx_ring {p}_ground expand_from={g0:.3} expand_to={g1:.3} @0,0.06,0 color={c1} ei=1.6 o=0.78{tring};\
                 vfx_ribbon {p}_spiral1 r={r1:.3} w0={wr:.3} taper=0.10 orbit_speed=5.5 @0,{oy:.3},0 color={c1} ei=1.5 o=0.72 blend=additive{trib};\
                 vfx_ribbon {p}_spiral2 r={r2:.3} w0={wr:.3} taper=0.12 orbit_speed=-4.8 @0,{oy2:.3},0 color={c2} o=0.62 blend=alpha{trib_dark};\
                 vfx_lightning {p}_spark1 a0={lx:.3},0.15,0 a1=-{lx:.3},{ly:.3},0 w0={lw:.3} jag={jag:.3} branches=3 flicker=18 color={c1} ei=1.8 o=0.85{tbolt};\
                 vfx_ground_crack {p}_crack r={cr:.3} color={c2} ei=1.4 o=0.74;\
                 vfx_debris {p}_rocks count=10 r={rd:.3} speed={dspd:.2} size={dsz:.3} color=#36323e;\
                 group @{p}_wake {p}_ground {p}_spiral1 {p}_spiral2 {p}_spark1 {p}_crack {p}_rocks;\
                 key @{p}_wake opacity 0 0 ease=step; key @{p}_wake opacity {tf:.3} 0.90 ease=expo_out; key @{p}_wake opacity {te:.3} 0 ease=quad_in;\
                 cam_fov {tf:.3} 78 0.14 ease=back_out; cam_fov {te:.3} 70 0.18 ease=quad_out;\
                 event {cl} {tf:.3} impact_frame {c1},0.055; event {cl} {tf:.3} cam_shake 0.42,0.30;\
                 sfx {ts:.3} {p}_powerup; sfx {tf:.3} {p}_awaken",
                p=prefix, c1=c1, c2=c2, trib=trib, trib_dark=trib_dark, tring=tring, tbolt=tbolt, cl=clip_name,
                g0=0.35*u, g1=2.6*u, r1=0.95*u, r2=1.18*u, wr=0.14*u, oy=0.35*u, oy2=0.95*u,
                lx=0.72*u, ly=1.65*u, lw=0.09*u, jag=0.24*u, cr=2.1*u, rd=1.15*u, dspd=2.6*u, dsz=0.12*u,
                ts=t_start, tf=t_fire, te=t_fade,
            ),
            _ => return Err(format!("unknown fx_anime template '{}' (use charge_orb|mach_beam|domain_horizon|spatial_tear|black_flash|slash_combo|hollow_purple|awakening_aura)", tpl)),
        };

        let full_script = format!("{}{}", auto_stacks, script);
        for sub in super::split_statements(&full_script) {
            let s = sub.trim();
            if !s.is_empty() {
                self.exec_one(s)?;
            }
        }
        if self.state.timeline.duration < t_fade {
            self.state.timeline.duration = t_fade;
        }
        Ok(())
    }
}
