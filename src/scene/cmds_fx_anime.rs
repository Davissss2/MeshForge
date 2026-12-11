// Composable AAA Anime VFX Block Library (`fx_anime <template> [prefix] [c1=#...] [c2=#...] [scale=1] [t_start=0] [t_fire=0.42] [parent=@r6:RightHand] [tex_ribbon=...] [tex_ring=...]`)
// Expands 1 line into 6-10 coordinated Sakuga layers with clean t=0 gating (zero leaked_at_t0),
// real easings, cam_fov punch, hitstop, impact_frame, and sfx markers!

use super::SceneEngine;

impl SceneEngine {
    pub(super) fn cmd_fx_anime(&mut self, args: &[String]) -> Result<(), String> {
        let tpl = args.first()
            .ok_or("usage: fx_anime charge_orb|mach_beam|domain_horizon|spatial_tear|black_flash|slash_combo [prefix] [c1=#...] [c2=#...] [scale=1] [t_start=0] [t_fire=0.42] [parent=@r6:RightHand] [tex_ribbon=...] [tex_ring=...]")?
            .to_lowercase();

        let mut prefix = format!("fx_{}", tpl);
        let mut c1 = match tpl.as_str() {
            "mach_beam" => "#ff1e3c",
            "domain_horizon" => "#6a2cff",
            "spatial_tear" => "#00b4ff",
            "black_flash" => "#ff1233",
            "slash_combo" => "#38e8ff",
            _ => "#ff2a55",
        }.to_string();
        let mut c2 = match tpl.as_str() {
            "domain_horizon" => "#00e5ff",
            "spatial_tear" => "#0a0814",
            "black_flash" => "#08060c",
            "slash_combo" => "#ffffff",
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
        let trib = if tex_ribbon.is_empty() { String::new() } else { format!(" texture={}", tex_ribbon) };
        let tring = if tex_ring.is_empty() { String::new() } else { format!(" texture={}", tex_ring) };
        let tbolt = if tex_bolt.is_empty() { String::new() } else { format!(" texture={}", tex_bolt) };
        let clip_name = if self.state.timeline.active_clip.is_empty() { "main".to_string() } else { self.state.timeline.active_clip.clone() };
        let t_post = (t_fire + 0.08).min(t_end);
        let t_fade = t_end.max(t_fire + 0.25);

        let script = match tpl.as_str() {
            "charge_orb" => format!(
                "vfx_orb {p}_core r={r_orb:.3} halo=1.45 color={c1}{par};\
                 vfx_ribbon {p}_rib1 r={r_rib:.3} w0={w_rib:.3} taper=0.12 orbit_speed=5.5 color={c1} blend=additive{par}{trib};\
                 vfx_ribbon {p}_rib2 r={r_rib2:.3} w0={w_rib:.3} taper=0.14 orbit_speed=-4.8 color={c2} blend=alpha{par}{trib};\
                 vfx_ring {p}_pulse expand_from={r_e0:.3} expand_to={r_e1:.3} color={c1}{par}{tring};\
                 vfx_burst {p}_sparks count=24 speed={spd:.2} spread=60 velocity_parallel=true color={c1}{par};\
                 key {p}_core scale {ts:.3} 0.25,0.25,0.25 ease=quad_in;\
                 key {p}_core scale {tf:.3} 1.35,1.35,1.35 ease=back_out;\
                 key {p}_core intensity {ts:.3} 1.2 ease=quad_in;\
                 key {p}_core intensity {tf:.3} 4.2 ease=expo_out;\
                 key {p}_pulse opacity 0 0 ease=step; key {p}_pulse opacity {tf:.3} 1 ease=expo_out; key {p}_pulse opacity {te:.3} 0 ease=quad_in;\
                 key {p}_sparks opacity 0 0 ease=step; key {p}_sparks opacity {tf:.3} 1 ease=step;\
                 cam_fov {ts:.3} 70 0.08 ease=quad_in; cam_fov {tf:.3} 60 0.10 ease=expo_out;\
                 sfx {ts:.3} {p}_charge; sfx {tf:.3} {p}_peak",
                p=prefix, c1=c1, c2=c2, par=par_arg, trib=trib, tring=tring,
                r_orb=0.20*u, r_rib=0.65*u, r_rib2=0.52*u, w_rib=0.16*u, r_e0=0.2*u, r_e1=1.8*u, spd=4.8*u,
                ts=t_start, tf=t_fire, te=t_fade,
            ),
            "mach_beam" => format!(
                "vfx_orb {p}_core r={r_orb:.3} halo=1.48 color={c1}{par};\
                 vfx_ribbon {p}_rib1 r={r_rib:.3} w0={w_rib:.3} taper=0.12 orbit_speed=6.2 color={c1} blend=additive{par}{trib};\
                 vfx_ribbon {p}_rib2 r={r_rib2:.3} w0={w_rib:.3} taper=0.15 orbit_speed=-5.4 color={c2} blend=alpha{par}{trib};\
                 vfx_beam {p}_beam a0=0,0,0 a1=0,0,{blen:.3} w0={bw:.3} w1={bw1:.3} tex_speed=3.5 color={c1} blend=additive{par}{trib};\
                 vfx_vortex_cone {p}_mach r0={mc0:.3} r1={mc1:.3} h={mch:.3} uv_scroll=3.2 color={c1} blend=additive{par}{trib};\
                 vfx_ring {p}_shock expand_from={s0:.3} expand_to={s1:.3} tilt=90,0,0 color={c1}{par}{tring};\
                 vfx_burst {p}_burst count=36 speed={spd:.2} spread=45 velocity_parallel=true color={c1}{par};\
                 vfx_ground_crack {p}_crack r={cr:.3} color={c1};\
                 group @{p}_fire {p}_beam {p}_mach {p}_shock {p}_burst {p}_crack;\
                 key @{p}_fire opacity 0 0 ease=step; key @{p}_fire opacity {tf:.3} 1 ease=expo_out; key @{p}_fire opacity {te:.3} 0 ease=quad_in;\
                 key {p}_beam width {tf:.3} {bw:.3} ease=back_out; key {p}_beam width {te:.3} {bw_end:.3} ease=quad_in;\
                 cam_fov {ts:.3} 70 0.08 ease=quad_in; cam_fov {tf:.3} 56 0.07 ease=expo_out; cam_fov {tp:.3} 84 0.14 ease=back_out;\
                 event {cl} {tf:.3} impact_frame #ffffff,0.065; event {cl} {tf:.3} cam_shake 0.55;\
                 hitstop {cl} {tf:.3} 0.06 scale=0.05;\
                 sfx {ts:.3} {p}_charge; sfx {tf:.3} {p}_fire",
                p=prefix, c1=c1, c2=c2, par=par_arg, trib=trib, tring=tring, cl=clip_name,
                r_orb=0.22*u, r_rib=0.72*u, r_rib2=0.58*u, w_rib=0.18*u,
                blen=4.6*u, bw=0.52*u, bw1=0.22*u, bw_end=0.04*u,
                mc0=0.18*u, mc1=1.35*u, mch=2.1*u, s0=0.25*u, s1=2.6*u, spd=6.8*u, cr=2.2*u,
                ts=t_start, tf=t_fire, tp=t_post, te=t_fade,
            ),
            "domain_horizon" => format!(
                "vfx_dome {p}_dome r={rd:.3} uv_scroll=0.5 color={c1} blend=alpha;\
                 vfx_ring {p}_horizon expand_from={h0:.3} expand_to={h1:.3} color={c2}{tring};\
                 vfx_ribbon {p}_orbit1 r={ro1:.3} w0={wr:.3} taper=0.12 orbit_speed=3.5 color={c2} blend=additive{trib};\
                 vfx_ribbon {p}_orbit2 r={ro2:.3} w0={wr:.3} taper=0.12 orbit_speed=-3.0 color={c1} blend=additive{trib};\
                 vfx_ground_crack {p}_crack r={cr:.3} color={c2};\
                 vfx_burst {p}_motes count=32 speed={spd:.2} spread=85 velocity_parallel=true color={c2};\
                 group @{p}_open {p}_dome {p}_horizon {p}_crack {p}_motes;\
                 key @{p}_open opacity 0 0 ease=step; key @{p}_open opacity {tf:.3} 0.92 ease=expo_out;\
                 key {p}_dome scale {tf:.3} 0.15,0.15,0.15 ease=expo_out; key {p}_dome scale {te:.3} 1.25,1.25,1.25 ease=expo_out;\
                 cam_fov {tf:.3} 88 0.18 ease=expo_out; event {cl} {tf:.3} impact_frame #ffffff,0.07; hitstop {cl} {tf:.3} 0.06 scale=0.05;\
                 sfx {ts:.3} {p}_handsign; sfx {tf:.3} {p}_expand",
                p=prefix, c1=c1, c2=c2, trib=trib, tring=tring, cl=clip_name,
                rd=3.2*u, h0=0.4*u, h1=3.8*u, ro1=1.4*u, ro2=1.9*u, wr=0.20*u, cr=2.8*u, spd=3.5*u,
                ts=t_start, tf=t_fire, te=t_fade,
            ),
            "spatial_tear" => format!(
                "vfx_beam {p}_ink a0=0,0,0 a1=0,0,{blen:.3} curve0={cv:.3} curve1=-{cv:.3} w0={bw:.3} w1={bw1:.3} color={c2} blend=alpha{par}{trib};\
                 vfx_lightning {p}_arc a0=0,0,0 a1=0,0,{blen:.3} w0={lw:.3} jag={jag:.3} branches=4 flicker=20 color={c1}{par}{tbolt};\
                 vfx_ribbon {p}_pull r={rp:.3} w0={wr:.3} taper=0.10 orbit_speed=7.0 color={c1} blend=additive{par}{trib};\
                 vfx_ring {p}_warp expand_from={w0:.3} expand_to={w1:.3} color={c1}{par}{tring};\
                 vfx_burst {p}_shards count=28 speed={spd:.2} spread=55 velocity_parallel=true color={c1}{par};\
                 group @{p}_tear {p}_ink {p}_arc {p}_warp {p}_shards;\
                 key @{p}_tear opacity 0 0 ease=step; key @{p}_tear opacity {tf:.3} 1 ease=expo_out; key @{p}_tear opacity {te:.3} 0 ease=quad_in;\
                 event {cl} {tf:.3} impact_frame #00d8ff,0.06; hitstop {cl} {tf:.3} 0.05 scale=0.05; sfx {tf:.3} {p}_tear",
                p=prefix, c1=c1, c2=c2, par=par_arg, trib=trib, tring=tring, tbolt=tbolt, cl=clip_name,
                blen=3.4*u, cv=0.55*u, bw=0.42*u, bw1=0.08*u, lw=0.14*u, jag=0.28*u, rp=0.85*u, wr=0.15*u, w0=0.25*u, w1=2.1*u, spd=5.5*u,
                tf=t_fire, te=t_fade,
            ),
            "black_flash" => format!(
                "vfx_orb {p}_dark r={r_orb:.3} halo=1.55 color={c2} blend=alpha{par};\
                 vfx_lightning {p}_bolt1 a0=0,0,0 a1={bx:.3},{by:.3},{bz:.3} w0={lw:.3} jag={jag:.3} branches=4 flicker=24 color={c1}{par}{tbolt};\
                 vfx_lightning {p}_bolt2 a0=0,0,0 a1=-{bx:.3},-{by:.3},{bz:.3} w0={lw:.3} jag={jag:.3} branches=4 flicker=24 color={c1}{par}{tbolt};\
                 vfx_mesh_slash {p}_ring_slash r={rs:.3} w={ws:.3} arc=240 color={c1} blend=additive{par};\
                 vfx_debris {p}_debris count=12 r={rd:.3} speed={dspd:.2} size={dsz:.3} color=#2a2630;\
                 vfx_ground_crack {p}_crack r={cr:.3} color={c1};\
                 vfx_burst {p}_sparks count=42 speed={spd:.2} spread=75 velocity_parallel=true color={c1}{par};\
                 group @{p}_hit {p}_dark {p}_bolt1 {p}_bolt2 {p}_ring_slash {p}_debris {p}_crack {p}_sparks;\
                 key @{p}_hit opacity 0 0 ease=step; key @{p}_hit opacity {tf:.3} 1 ease=expo_out; key @{p}_hit opacity {te:.3} 0 ease=quad_in;\
                 cam_fov {tf:.3} 52 0.06 ease=expo_out; cam_fov {tp:.3} 82 0.14 ease=back_out;\
                 event {cl} {tf:.3} impact_frame #ffffff,0.075; event {cl} {tf:.3} cam_shake 0.7;\
                 hitstop {cl} {tf:.3} 0.08 scale=0.04; sfx {tf:.3} {p}_black_flash",
                p=prefix, c1=c1, c2=c2, par=par_arg, tbolt=tbolt, cl=clip_name,
                r_orb=0.35*u, bx=1.4*u, by=0.8*u, bz=1.5*u, lw=0.15*u, jag=0.32*u, rs=1.45*u, ws=0.45*u,
                rd=0.6*u, dspd=4.6*u, dsz=0.16*u, cr=2.4*u, spd=7.5*u,
                tf=t_fire, tp=t_post, te=t_fade,
            ),
            "slash_combo" => format!(
                "vfx_mesh_slash {p}_arc1 r={rs:.3} w={ws:.3} arc=185 color={c1} blend=additive rot=18,0,-22{par}{trib};\
                 vfx_mesh_slash {p}_arc2 r={rs2:.3} w={ws:.3} arc=170 color={c2} blend=additive rot=-16,0,26{par}{trib};\
                 vfx_ring {p}_wave expand_from={w0:.3} expand_to={w1:.3} color={c1}{tring};\
                 vfx_burst {p}_sparks count=28 speed={spd:.2} spread=60 velocity_parallel=true color={c1}{par};\
                 group @{p}_cut {p}_arc1 {p}_arc2 {p}_wave {p}_sparks;\
                 key @{p}_cut opacity 0 0 ease=step; key @{p}_cut opacity {tf:.3} 1 ease=expo_out; key @{p}_cut opacity {te:.3} 0 ease=quad_in;\
                 key {p}_arc1 rot {tf:.3} 18,-45,-22 ease=expo_out; key {p}_arc1 rot {te:.3} 18,95,-22 ease=expo_out;\
                 event {cl} {tf:.3} impact_frame #ffffff,0.055; hitstop {cl} {tf:.3} 0.05 scale=0.05; sfx {tf:.3} {p}_slash",
                p=prefix, c1=c1, c2=c2, par=par_arg, trib=trib, tring=tring, cl=clip_name,
                rs=1.5*u, rs2=1.25*u, ws=0.48*u, w0=0.3*u, w1=2.2*u, spd=5.5*u,
                tf=t_fire, te=t_fade,
            ),
            _ => return Err(format!("unknown fx_anime template '{}' (use charge_orb|mach_beam|domain_horizon|spatial_tear|black_flash|slash_combo)", tpl)),
        };

        for sub in super::split_statements(&script) {
            let s = sub.trim();
            if !s.is_empty() {
                self.exec_one(s)?;
            }
        }
        Ok(())
    }
}
