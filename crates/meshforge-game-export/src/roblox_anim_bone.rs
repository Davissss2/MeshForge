// Standalone Roblox Runtime `Bone.Transform` Player Generator (Skinned Mesh Custom Rigs)
// Drives `Bone.Transform` directly via `RunService.Stepped` with frame interpolation, real easing,
// and marker callbacks (`Windup`, `TrailOn`, `Hit`, `TrailOff`) — works immediately in Studio and live
// servers BEFORE publishing an AnimationId on Creator Hub!

use meshforge_engine::anim::AnimClip;
use meshforge_engine::rig::RigDef;

use super::roblox_anim::{
    frame_roblox_easing, luau_str, mat3_to_quat, mf_delta_to_roblox_char_scaled, sample_clip_deltas,
    RobloxAnimExportOptions,
};

const METERS_TO_STUDS: f32 = 3.57;

/// Emit a self-contained `--!strict` Luau runtime `Bone.Transform` animation player for Skinned Mesh rigs.
/// Works as a Polaris ModuleScript (`Play(model, opts?) -> Handle`) when `opts.polaris_module` is true,
/// or as a direct auto-playing Studio/Client runtime script when `opts.polaris_module` is false.
pub fn build_roblox_bone_transform_luau(
    rig: &RigDef,
    clip: &AnimClip,
    fps: f32,
    looping: bool,
    target_npc: &str,
    auto_play: bool,
    opts: &RobloxAnimExportOptions,
) -> String {
    let (times, all_deltas, _, _) = sample_clip_deltas(rig, clip, fps);
    let dur = clip.duration.max(0.1);
    let u_scale = opts.studs_scale.unwrap_or(METERS_TO_STUDS);
    let safe_clip = clip.name.replace(['\r', '\n'], " ");
    let baked_dense = times.len() >= 6;

    let mut out = String::with_capacity(8192);
    out.push_str(&format!(
        "--!strict\n\
         -- MeshForge Runtime Bone.Transform Player (Skinned Mesh Custom Rig — Zero AnimationId Required)\n\
         -- Clip: {} | Duration: {:.2}s | Frames: {} | Bones: {} | Looped: {}\n\
         local RunService = game:GetService(\"RunService\")\n\n\
         export type BonePlayOptions = {{\n\
         \tSpeed: number?,\n\
         \tLooped: boolean?,\n\
         \tWeight: number?,\n\
         \tOnMarker: ((name: string, value: string) -> ())?,\n\
         \tOnEnded: (() -> ())?,\n\
         }}\n\n\
         export type BoneAnimHandle = {{\n\
         \tClipName: string,\n\
         \tDuration: number,\n\
         \tIsPlaying: () -> boolean,\n\
         \tSetSpeed: (speed: number) -> (),\n\
         \tSetTime: (t: number) -> (),\n\
         \tPause: () -> (),\n\
         \tResume: () -> (),\n\
         \tStop: () -> (),\n\
         \tDestroy: () -> (),\n\
         }}\n\n\
         local CLIP_NAME = {}\n\
         local TARGET_NPC = {}\n\
         local RIG_TYPE = \"skinned\"\n\
         local DEFAULT_LOOPED = {}\n\
         local DURATION = {:.4}\n\n\
         local BONE_NAMES: {{ string }} = {{\n",
        safe_clip, dur, times.len(), rig.bones.len(), looping,
        luau_str(&safe_clip),
        luau_str(target_npc),
        if looping { "true" } else { "false" },
        dur,
    ));

    for b in &rig.bones {
        if b.name == "HumanoidRootPart" {
            continue;
        }
        out.push_str(&format!("\t{},\n", luau_str(&b.name)));
    }
    out.push_str("}\n\nlocal FRAMES: { any } = {\n");

    for (ti, &t) in times.iter().enumerate() {
        let deltas = &all_deltas[ti];
        let (raw_es_name, raw_ed_name, raw_es_tok, _) = frame_roblox_easing(clip, t, opts.default_ease.as_deref());
        let (es_name, ed_name) = if baked_dense && opts.default_ease.is_none() && raw_es_tok != 1 {
            ("Linear", "InOut")
        } else {
            (raw_es_name, raw_ed_name)
        };
        out.push_str(&format!("\t{{{:.4}, {{", t));
        let mut first = true;
        for (bi, b) in rig.bones.iter().enumerate() {
            if b.name == "HumanoidRootPart" {
                continue;
            }
            let (tr, rot) = mf_delta_to_roblox_char_scaled(&deltas[bi].m, u_scale);
            let q = mat3_to_quat(&rot);
            let has_pos = tr[0].abs() > 1e-4 || tr[1].abs() > 1e-4 || tr[2].abs() > 1e-4;
            let has_rot = (1.0 - q[3].abs()) > 1e-5;
            if !has_pos && !has_rot {
                continue;
            }
            if !first {
                out.push_str(", ");
            }
            first = false;
            if has_pos {
                out.push_str(&format!(
                    "[{}]={{{:.4},{:.4},{:.4},{:.5},{:.5},{:.5},{:.5}}}",
                    luau_str(&b.name), tr[0], tr[1], tr[2], q[0], q[1], q[2], q[3]
                ));
            } else {
                out.push_str(&format!(
                    "[{}]={{{:.5},{:.5},{:.5},{:.5}}}",
                    luau_str(&b.name), q[0], q[1], q[2], q[3]
                ));
            }
        }
        out.push_str(&format!("}}, {}, {}}},\n", luau_str(es_name), luau_str(ed_name)));
    }

    out.push_str("}\n\nlocal EVENTS: { { any } } = {\n");
    for ev in &clip.events {
        out.push_str(&format!(
            "\t{{{:.4}, {}, {}}},\n",
            ev.time.clamp(0.0, dur),
            luau_str(&ev.name),
            luau_str(&ev.arg),
        ));
    }
    out.push_str("}\n\n");
    out.push_str(BONE_TRANSFORM_RUNTIME);

    if opts.polaris_module {
        out.push_str("\nreturn BoneAnimPlayer\n");
    } else if auto_play {
        out.push_str(
            r#"
-- Auto-discover target Skinned Mesh Model and play via Bone.Transform immediately
local function findSkinnedTarget(): Instance?
	if TARGET_NPC ~= "" then
		local exact = workspace:FindFirstChild(TARGET_NPC, true)
		if exact then return exact end
	end
	for _, d in ipairs(workspace:GetDescendants()) do
		if d:IsA("Bone") then
			local m = d:FindFirstAncestorOfClass("Model")
			if m then return m end
		end
	end
	return nil
end

local _target = findSkinnedTarget()
if _target then
	BoneAnimPlayer.Play(_target, { Looped = DEFAULT_LOOPED })
	print(string.format("MESHFORGE BONE.TRANSFORM PLAYER OK -> %s (%s, %d bones, %.2fs)", _target:GetFullName(), CLIP_NAME, #BONE_NAMES, DURATION))
else
	warn("[MeshForge BoneAnimPlayer] No Skinned Mesh Model with Bone instances found in Workspace for clip: " .. CLIP_NAME)
end
"#,
        );
    } else {
        out.push_str("\nreturn BoneAnimPlayer\n");
    }
    out
}

const BONE_TRANSFORM_RUNTIME: &str = r#"local BoneAnimPlayer = {}
BoneAnimPlayer.ClipName = CLIP_NAME
BoneAnimPlayer.Duration = DURATION
BoneAnimPlayer.RigType = RIG_TYPE
BoneAnimPlayer.BoneNames = BONE_NAMES
BoneAnimPlayer.Events = EVENTS

local function toCF(d: { number }?): CFrame
	if not d then return CFrame.identity end
	if #d == 7 then
		return CFrame.new(d[1], d[2], d[3], d[4], d[5], d[6], d[7])
	end
	return CFrame.new(0, 0, 0, d[1], d[2], d[3], d[4])
end

local function shapeAlpha(a: number, style: string?): number
	if style == "Constant" then return 0 end
	if style == "Cubic" then
		return if a < 0.5 then (4 * a * a * a) else (1 - ((-2 * a + 2) ^ 3) * 0.5)
	end
	if style == "Elastic" then
		if a <= 0 or a >= 1 then return a end
		return (2 ^ (-10 * a)) * math.sin((a * 10 - 0.75) * (2 * math.pi / 3)) + 1
	end
	if style == "Bounce" then
		local x = 1 - a
		if x < 1 / 2.75 then return 1 - 7.5625 * x * x end
		if x < 2 / 2.75 then x -= 1.5 / 2.75; return 1 - (7.5625 * x * x + 0.75) end
		if x < 2.5 / 2.75 then x -= 2.25 / 2.75; return 1 - (7.5625 * x * x + 0.9375) end
		x -= 2.625 / 2.75; return 1 - (7.5625 * x * x + 0.984375)
	end
	return a
end

local function collectBones(root: Instance): { [string]: Bone }
	local exact: { [string]: Bone } = {}
	local lowerMap: { [string]: Bone } = {}
	for _, d in ipairs(root:GetDescendants()) do
		if d:IsA("Bone") then
			exact[d.Name] = d
			lowerMap[string.lower(d.Name)] = d
		end
	end
	local resolved: { [string]: Bone } = {}
	for _, bname in ipairs(BONE_NAMES) do
		local b = exact[bname] or lowerMap[string.lower(bname)]
		if b then
			resolved[bname] = b
		end
	end
	return resolved
end

function BoneAnimPlayer.Play(targetModel: Instance, opts: BonePlayOptions?): BoneAnimHandle
	local bones = collectBones(targetModel)
	local speed = if opts and opts.Speed ~= nil then opts.Speed else 1.0
	local looped = if opts and opts.Looped ~= nil then opts.Looped else DEFAULT_LOOPED
	local weight = math.clamp(if opts and opts.Weight ~= nil then opts.Weight else 1.0, 0, 1)
	local onMarker = if opts then opts.OnMarker else nil
	local onEnded = if opts then opts.OnEnded else nil

	local elapsed = 0
	local prevElapsed = -1e-4
	local playing = true
	local conn: RBXScriptConnection? = nil

	local function applyAt(t: number)
		if #FRAMES == 0 then return end
		local f0 = FRAMES[1]
		local f1 = FRAMES[#FRAMES]
		for i = 1, #FRAMES - 1 do
			if t >= FRAMES[i][1] and t <= FRAMES[i + 1][1] then
				f0 = FRAMES[i]
				f1 = FRAMES[i + 1]
				break
			end
		end
		local span = math.max((f1[1] :: number) - (f0[1] :: number), 1e-4)
		local alpha = shapeAlpha(math.clamp((t - (f0[1] :: number)) / span, 0, 1), f0[3])
		local map0 = f0[2]
		local map1 = f1[2]
		for bname, bone in pairs(bones) do
			local c0 = toCF(map0[bname])
			local c1 = toCF(map1[bname])
			local sampled = c0:Lerp(c1, alpha)
			bone.Transform = if weight >= 0.999 then sampled else CFrame.identity:Lerp(sampled, weight)
		end
	end

	local function fireMarkers(tPrev: number, tCur: number)
		if not onMarker then return end
		for _, ev in ipairs(EVENTS) do
			local et = ev[1] :: number
			if et > tPrev and et <= tCur then
				onMarker(ev[2] :: string, ev[3] :: string)
			end
		end
	end

	local function stop()
		playing = false
		if conn then
			conn:Disconnect()
			conn = nil
		end
		for _, bone in pairs(bones) do
			bone.Transform = CFrame.identity
		end
	end

	applyAt(0)
	conn = RunService.Stepped:Connect(function(_, dt: number)
		if not playing then return end
		if not targetModel.Parent then
			stop()
			return
		end
		local nextT = elapsed + dt * speed
		if looped then
			if nextT >= DURATION then
				fireMarkers(prevElapsed, DURATION)
				nextT = nextT % DURATION
				prevElapsed = -1e-4
				fireMarkers(prevElapsed, nextT)
			else
				fireMarkers(prevElapsed, nextT)
			end
			elapsed = nextT
			prevElapsed = elapsed
			applyAt(elapsed)
		else
			local clamped = math.min(nextT, DURATION)
			fireMarkers(prevElapsed, clamped)
			elapsed = clamped
			prevElapsed = elapsed
			applyAt(elapsed)
			if elapsed >= DURATION then
				playing = false
				if conn then conn:Disconnect(); conn = nil end
				if onEnded then onEnded() end
			end
		end
	end)

	return {
		ClipName = CLIP_NAME,
		Duration = DURATION,
		IsPlaying = function() return playing end,
		SetSpeed = function(s: number) speed = s end,
		SetTime = function(t: number)
			elapsed = math.clamp(t, 0, DURATION)
			prevElapsed = elapsed
			applyAt(elapsed)
		end,
		Pause = function() playing = false end,
		Resume = function() playing = true end,
		Stop = stop,
		Destroy = stop,
	}
end
"#;
