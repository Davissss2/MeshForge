// 1-Command AAA Composite 3D VFX Blueprints (`fx <id> <kind> [@x,y,z] [s=1] [c1=#hex] [c2=#hex] [dur=2.0] [shake=0.1]`)
// Spawns coordinated multi-mesh VFX (Fresnel core + refractive distortion shell + ground AoE + curl-noise/debris emitters + dynamic light + shake)

use super::SceneEngine;

impl SceneEngine {
    pub(super) fn cmd_fx(&mut self, args: &[String]) -> Result<(), String> {
        let id = args
            .first()
            .ok_or("usage: fx <id> fireball|slash_combo|portal|lightning_strike|ground_slam|laser_beam|holy_aura|blackhole|ice_nova [@x,y,z] [s=1] [c1=#hex] [c2=#hex]")?
            .clone();
        let kind = args.get(1).map(|s| s.to_lowercase()).unwrap_or_else(|| "fireball".into());
        let mut pos = [0.0f32, 1.1, 0.0];
        let mut scale = 1.0f32;
        let mut c1_opt: Option<String> = None;
        let mut c2_opt: Option<String> = None;
        let mut dur = 2.0f32;
        let mut shake = 0.0f32;

        for tok in args.get(2..).unwrap_or(&[]) {
            if let Some(rest) = tok.strip_prefix('@') {
                pos = self.resolve_pos_expr(rest);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "s" | "scale" => scale = v.parse::<f32>().unwrap_or(1.0).clamp(0.15, 8.0),
                    "c1" => c1_opt = Some(v.to_string()),
                    "c2" => c2_opt = Some(v.to_string()),
                    "dur" | "duration" => dur = v.parse::<f32>().unwrap_or(2.0).clamp(0.4, 10.0),
                    "shake" => shake = v.parse::<f32>().unwrap_or(0.12).clamp(0.0, 1.2),
                    _ => {}
                }
            }
        }

        let (px, py, pz) = (pos[0], pos[1], pos[2]);
        let s = scale;
        let script = match kind.as_str() {
            "slash" | "slash_combo" | "sword_slash" => {
                let c1 = c1_opt.as_deref().unwrap_or("#0066ff");
                let c2 = c2_opt.as_deref().unwrap_or("#aaf8ff");
                format!(
                    "vfx {id}_stk template slash; vfx {id}_stk new dur={dur:.2}; \
                    vfx {id}_stk set blade_arc c1={c1} c2={c2}; \
                    mat {id}_mat #ffffff vfx={id}_stk blend=add soft=0.35 fresnel=1.4 disp=0.04; \
                    mat {id}_ref {c2} blend=refract refract=0.45 o=0.55 soft=0.4 fresnel=1.2; \
                    vfx_arc {id}_arc1 {r0:.2},{r1:.2},225,28,36 @{px:.2},{py:.2},{pz:.2} r=10,0,-14 m={id}_mat; \
                    vfx_arc {id}_arc2 {r0b:.2},{r1b:.2},185,-22,32 @{px:.2},{py2:.2},{pz:.2} r=-12,35,16 m={id}_mat; \
                    vfx_arc {id}_warp {r0:.2},{r1w:.2},215,24,28 @{px:.2},{py:.2},{pz:.2} r=10,0,-14 m={id}_ref; \
                    emitter {id}_sparks sparks @{px:.2},{py:.2},{pz:.2} count=64 speed=3.4 c1={c2} c2={c1} turb=0.35 bounce=0.5 light=1.8; \
                    light {id}_lt point @{px:.2},{py:.2},{pz:.2} c={c2} i=2.4",
                    id = id, dur = dur, c1 = c1, c2 = c2, px = px, py = py, pz = pz,
                    r0 = 0.55 * s, r1 = 1.85 * s, r0b = 0.72 * s, r1b = 1.65 * s, r1w = 2.05 * s, py2 = py + 0.14 * s
                )
            }
            "portal" | "arcane" => {
                let c1 = c1_opt.as_deref().unwrap_or("#6611ff");
                let c2 = c2_opt.as_deref().unwrap_or("#00f0ff");
                format!(
                    "vfx {id}_stk template portal; vfx {id}_stk new dur={dur:.2}; \
                    vfx {id}_stk set spiral_core c1={c1} c2={c2}; \
                    mat {id}_mat #ffffff vfx={id}_stk blend=add soft=0.45 fresnel=1.8 disp=0.05; \
                    mat {id}_ref {c2} blend=refract refract=0.55 o=0.6 soft=0.4 fresnel=1.5; \
                    vfx_ring {id}_disc 0.0,{r:.2},44 @{px:.2},{py:.2},{pz:.2} r=90,0,0 m={id}_mat; \
                    vfx_ring {id}_warp 0.0,{rw:.2},36 @{px:.2},{py:.2},{pz2:.2} r=90,0,0 m={id}_ref; \
                    vfx_ring {id}_ground 0.0,{rg:.2},40 @{px:.2},0.05,{pz:.2} m={id}_mat; \
                    emitter {id}_orb magic @{px:.2},{py:.2},{pz:.2} count=72 rad={er:.2} vortex=3.8 turb=0.38 c1={c2} c2={c1} light=2.0; \
                    light {id}_lt point @{px:.2},{py:.2},{pz2:.2} c={c2} i=2.6",
                    id = id, dur = dur, c1 = c1, c2 = c2, px = px, py = py, pz = pz,
                    r = 1.45 * s, rw = 1.65 * s, rg = 1.55 * s, er = 1.25 * s, pz2 = pz + 0.15 * s
                )
            }
            "lightning" | "lightning_strike" | "bolt" => {
                let c1 = c1_opt.as_deref().unwrap_or("#2266ff");
                let c2 = c2_opt.as_deref().unwrap_or("#ccf8ff");
                format!(
                    "vfx {id}_stk template lightning; vfx {id}_stk new dur={dur:.2}; \
                    vfx {id}_ring_stk template shockwave; \
                    mat {id}_bolt_m #ffffff vfx={id}_stk blend=add soft=0.35 fresnel=2.0 disp=0.05; \
                    mat {id}_ring_m #ffffff vfx={id}_ring_stk blend=add soft=0.4; \
                    mat {id}_ref {c2} blend=refract refract=0.5 o=0.5 soft=0.35 fresnel=1.6; \
                    vfx_quad {id}_q1 {w:.2},{h:.2} @{px:.2},{cy:.2},{pz:.2} m={id}_bolt_m; \
                    vfx_quad {id}_q2 {w:.2},{h:.2} @{px:.2},{cy:.2},{pz:.2} r=0,90,0 m={id}_bolt_m; \
                    vfx_cone {id}_shell {cr0:.2},{cr1:.2},{h:.2},24 @{px:.2},{cy:.2},{pz:.2} m={id}_ref; \
                    vfx_ring {id}_impact 0.0,{ri:.2},40 @{px:.2},0.06,{pz:.2} m={id}_ring_m; \
                    emitter {id}_sparks burst @{px:.2},0.25,{pz:.2} count=72 speed=3.8 c1={c2} c2={c1} bounce=0.55 turb=0.3 light=2.8; \
                    light {id}_lt point @{px:.2},{py:.2},{pz:.2} c={c2} i=3.2",
                    id = id, dur = dur, c1 = c1, c2 = c2, px = px, py = py.max(0.8), pz = pz,
                    w = 1.35 * s, h = 3.8 * s, cy = 1.9 * s, cr0 = 0.55 * s, cr1 = 0.25 * s, ri = 1.9 * s
                )
            }
            "ground_slam" | "slam" | "impact" | "crater" => {
                let c1 = c1_opt.as_deref().unwrap_or("#cc2200");
                let c2 = c2_opt.as_deref().unwrap_or("#ffdd55");
                format!(
                    "vfx {id}_stk template ground_slam; vfx {id}_stk new dur={dur:.2}; \
                    vfx {id}_stk set molten_cracks c1={c1} c2={c2}; \
                    mat {id}_mat #ffffff vfx={id}_stk blend=add soft=0.45 fresnel=1.2; \
                    mat {id}_ref {c2} blend=refract refract=0.6 o=0.65 soft=0.4 fresnel=1.8 disp=0.05; \
                    vfx_ring {id}_crater 0.0,{r:.2},44 @{px:.2},0.06,{pz:.2} m={id}_mat; \
                    vfx_dome {id}_wave {rd:.2},{hd:.2},32,14 @{px:.2},0.02,{pz:.2} m={id}_ref; \
                    emitter {id}_debris debris @{px:.2},0.18,{pz:.2} count=32 speed=3.6 bounce=0.45; \
                    emitter {id}_sparks burst @{px:.2},0.22,{pz:.2} count=80 speed=3.8 c1={c2} c2={c1} bounce=0.55 turb=0.35 light=2.6; \
                    light {id}_lt point @{px:.2},0.85,{pz:.2} c={c2} i=2.8",
                    id = id, dur = dur, c1 = c1, c2 = c2, px = px, pz = pz,
                    r = 2.4 * s, rd = 1.75 * s, hd = 1.1 * s
                )
            }
            "laser" | "laser_beam" | "beam" => {
                let c1 = c1_opt.as_deref().unwrap_or("#0055ff");
                let c2 = c2_opt.as_deref().unwrap_or("#55f4ff");
                format!(
                    "vfx {id}_stk template beam; vfx {id}_stk new dur={dur:.2}; \
                    vfx {id}_stk set beam_core c1={c1} c2={c2}; \
                    mat {id}_core_m #ffffff vfx={id}_stk blend=add soft=0.35 fresnel=2.2 disp=0.04; \
                    mat {id}_ref {c2} blend=refract refract=0.5 o=0.55 soft=0.4 fresnel=1.8; \
                    vfx_cone {id}_beam {rb:.2},{rt:.2},{len:.2},28 @{px:.2},{py:.2},{pz:.2} r=0,0,90 m={id}_core_m; \
                    vfx_cone {id}_halo {rb2:.2},{rt2:.2},{len:.2},24 @{px:.2},{py:.2},{pz:.2} r=0,0,90 m={id}_ref; \
                    emitter {id}_sparks magic @{px:.2},{py:.2},{pz:.2} count=64 rad={er:.2} vortex=4.5 turb=0.3 c1={c2} c2={c1} light=2.4; \
                    light {id}_lt point @{px:.2},{py:.2},{pz:.2} c={c2} i=2.8",
                    id = id, dur = dur, c1 = c1, c2 = c2, px = px, py = py, pz = pz,
                    rb = 0.24 * s, rt = 0.34 * s, rb2 = 0.42 * s, rt2 = 0.56 * s, len = 3.8 * s, er = 0.45 * s
                )
            }
            "holy" | "holy_aura" | "aura" => {
                let c1 = c1_opt.as_deref().unwrap_or("#ff9900");
                let c2 = c2_opt.as_deref().unwrap_or("#fff6cc");
                format!(
                    "vfx {id}_stk template holy_aura; vfx {id}_stk new dur={dur:.2}; \
                    mat {id}_mat #ffffff vfx={id}_stk blend=add soft=0.45 fresnel=2.0 disp=0.03; \
                    vfx_ring {id}_rune 0.0,{r:.2},44 @{px:.2},0.06,{pz:.2} m={id}_mat; \
                    vfx_cone {id}_pillar {rp:.2},{rp2:.2},{hp:.2},32 @{px:.2},{cy:.2},{pz:.2} m={id}_mat; \
                    emitter {id}_motes magic @{px:.2},0.2,{pz:.2} count=68 rad={er:.2} vortex=1.8 grav=0.8 turb=0.35 c1={c2} c2={c1} light=2.0; \
                    light {id}_lt point @{px:.2},{py:.2},{pz:.2} c={c2} i=2.4",
                    id = id, dur = dur, c1 = c1, c2 = c2, px = px, py = py, pz = pz,
                    r = 1.9 * s, rp = 1.05 * s, rp2 = 1.35 * s, hp = 2.6 * s, cy = 1.3 * s, er = 1.3 * s
                )
            }
            "blackhole" | "void" => {
                let c1 = c1_opt.as_deref().unwrap_or("#5500ee");
                let c2 = c2_opt.as_deref().unwrap_or("#ff66ff");
                format!(
                    "vfx {id}_stk template blackhole; vfx {id}_stk new dur={dur:.2}; \
                    mat {id}_core #04020a r=0.05 m=0.1 shade=unlit; \
                    mat {id}_disk_m #ffffff vfx={id}_stk blend=add soft=0.4 fresnel=1.6 disp=0.04; \
                    mat {id}_lens {c2} blend=refract refract=0.95 o=0.85 soft=0.35 fresnel=2.6 disp=0.03; \
                    vfx_sphere {id}_eh {reh:.2},28,18 @{px:.2},{py:.2},{pz:.2} m={id}_core; \
                    vfx_sphere {id}_lensing {rln:.2},28,18 @{px:.2},{py:.2},{pz:.2} m={id}_lens; \
                    vfx_ring {id}_accretion {ra0:.2},{ra1:.2},48 @{px:.2},{py:.2},{pz:.2} r=18,0,-12 m={id}_disk_m; \
                    emitter {id}_vortex vortex @{px:.2},{py:.2},{pz:.2} count=88 rad={er:.2} vortex=5.2 turb=0.45 c1={c2} c2={c1} light=2.2; \
                    light {id}_lt point @{px:.2},{py:.2},{pz:.2} c={c2} i=2.4",
                    id = id, dur = dur, c1 = c1, c2 = c2, px = px, py = py, pz = pz,
                    reh = 0.52 * s, rln = 1.15 * s, ra0 = 0.58 * s, ra1 = 2.15 * s, er = 1.65 * s
                )
            }
            "ice" | "ice_nova" | "frost" => {
                let c1 = c1_opt.as_deref().unwrap_or("#0066dd");
                let c2 = c2_opt.as_deref().unwrap_or("#ccf8ff");
                format!(
                    "vfx {id}_stk template ice_shatter; vfx {id}_stk new dur={dur:.2}; \
                    mat {id}_mat #ffffff vfx={id}_stk blend=add soft=0.4 fresnel=2.2; \
                    mat {id}_ref {c2} blend=refract refract=0.55 o=0.6 soft=0.4 fresnel=2.4 disp=0.04; \
                    vfx_ring {id}_frost 0.0,{r:.2},44 @{px:.2},0.06,{pz:.2} m={id}_mat; \
                    vfx_dome {id}_dome {rd:.2},{hd:.2},32,14 @{px:.2},0.02,{pz:.2} m={id}_ref; \
                    emitter {id}_shards debris @{px:.2},0.3,{pz:.2} count=36 speed=3.2 c1=#99eeff c2=#2277cc bounce=0.45 mesh=shard; \
                    emitter {id}_mist snow @{px:.2},0.4,{pz:.2} count=64 rad={er:.2} turb=0.55 c1={c2} c2={c1} light=1.8; \
                    light {id}_lt point @{px:.2},{py:.2},{pz:.2} c={c2} i=2.4",
                    id = id, dur = dur, c1 = c1, c2 = c2, px = px, py = py, pz = pz,
                    r = 2.2 * s, rd = 1.45 * s, hd = 1.35 * s, er = 1.6 * s
                )
            }
            _ => {
                // "fireball" | "inferno" | "explosion" (default AAA blackbody inferno + heat-haze shell + embers + smoke!)
                let c1 = c1_opt.as_deref().unwrap_or("#991100");
                let c2 = c2_opt.as_deref().unwrap_or("#ff8800");
                format!(
                    "vfx {id}_stk template fireball; vfx {id}_stk new dur={dur:.2}; \
                    vfx {id}_stk set base_fire c1={c1} c2={c2} bb=1 tile=1; \
                    mat {id}_core_m #ffffff vfx={id}_stk blend=add soft=0.42 fresnel=1.8 disp=0.06; \
                    mat {id}_heat {c2} blend=refract refract=0.52 o=0.55 soft=0.45 fresnel=1.4 disp=0.04; \
                    vfx_sphere {id}_core {rc:.2},28,18 @{px:.2},{py:.2},{pz:.2} m={id}_core_m; \
                    vfx_sphere {id}_haze {rh:.2},24,14 @{px:.2},{py:.2},{pz:.2} m={id}_heat; \
                    vfx_ring {id}_glow 0.0,{rg:.2},40 @{px:.2},0.05,{pz:.2} m={id}_core_m; \
                    emitter {id}_fire fire @{px:.2},{py:.2},{pz:.2} count=64 rad={er:.2} turb=0.55 c1=#ffee77 c2={c1} light=2.4; \
                    emitter {id}_smoke smoke @{px:.2},{py2:.2},{pz:.2} count=32 rad={er:.2} turb=0.65; \
                    emitter {id}_embers burst @{px:.2},{py:.2},{pz:.2} count=56 speed=3.2 c1=#ffffcc c2={c2} bounce=0.5 turb=0.35; \
                    light {id}_lt point @{px:.2},{py:.2},{pz:.2} c=#ff9933 i=2.8",
                    id = id, dur = dur, c1 = c1, c2 = c2, px = px, py = py, pz = pz,
                    rc = 0.78 * s, rh = 1.18 * s, rg = 1.75 * s, er = 0.48 * s, py2 = py + 0.35 * s
                )
            }
        };

        let mut full_script = script;
        if shake > 0.001 {
            full_script.push_str(&format!("; cam shake amp={:.3} freq=26 start=0 dur={:.2}", shake, (dur * 0.45).max(0.3)));
        }
        let rep = self.exec(&full_script);
        if !rep.errors.is_empty() {
            return Err(rep.errors.join(" | "));
        }
        if self.state.timeline.duration < dur {
            self.state.timeline.duration = dur;
        }
        Ok(())
    }
}
