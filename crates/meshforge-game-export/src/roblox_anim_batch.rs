// Batch Roblox Studio Animation Bundle Compiler
// Emits 1 unified Luau installer script that creates N KeyframeSequences (with R6/R15 C0 fallback axes +
// KeyframeMarkers like Hit/TrailOn/Cast/Expand) into ReplicatedStorage.<dest_folder> and optionally mirrors
// clones into ServerStorage.<mirror_folder> in a single execution!

use meshforge_engine::anim::AnimClip;
use meshforge_engine::rig::RigDef;
use super::roblox_anim::{
    detect_rig_type, frame_roblox_easing, luau_str, mat3_to_quat, mf_delta_to_roblox_char,
    sample_clip_deltas,
};

pub struct BatchAnimClip<'a> {
    pub rig: &'a RigDef,
    pub clip: &'a AnimClip,
    pub fps: f32,
    pub looping: bool,
    pub rig_type_hint: Option<&'a str>,
}

pub fn build_roblox_anim_bundle_luau(
    clips: &[BatchAnimClip<'_>],
    dest_folder: &str,
    mirror_server_storage: bool,
    mirror_folder: &str,
    default_ease: Option<&str>,
) -> String {
    let clean_dest = dest_folder
        .trim()
        .trim_start_matches("ReplicatedStorage.")
        .trim_start_matches("ReplicatedStorage/");
    let clean_dest = if clean_dest.is_empty() { "AnimationSources" } else { clean_dest };
    let clean_mirror = mirror_folder
        .trim()
        .trim_start_matches("ServerStorage.")
        .trim_start_matches("ServerStorage/");
    let clean_mirror = if clean_mirror.is_empty() { "Animations" } else { clean_mirror };

    let mut out = String::with_capacity(clips.len() * 4096 + 4096);
    out.push_str(&format!(
        "-- MeshForge Roblox Batch Animation Bundle Installer ({} clips)\n\
         -- Installs all KeyframeSequences (with exact R6/R15 C0 axes + KeyframeMarkers) in 1 execution.\n\
         local ReplicatedStorage = game:GetService(\"ReplicatedStorage\")\n\
         local ServerStorage = game:GetService(\"ServerStorage\")\n\
         local DEST_FOLDER = {}\n\
         local MIRROR_SERVER = {}\n\
         local MIRROR_FOLDER = {}\n\n\
         local CLIPS = {{\n",
        clips.len(),
        luau_str(clean_dest),
        if mirror_server_storage { "true" } else { "false" },
        luau_str(clean_mirror),
    ));

    for item in clips {
        let (times, all_deltas, _, _) = sample_clip_deltas(item.rig, item.clip, item.fps);
        let dur = item.clip.duration.max(0.1);
        let safe_name = item.clip.name.replace(['\r', '\n'], " ");
        let rtype = detect_rig_type(item.rig, item.rig_type_hint);

        out.push_str(&format!(
            "  {{\n    name = {}, rig_type = {}, looped = {}, duration = {:.4},\n    hierarchy = {{",
            luau_str(&safe_name),
            luau_str(rtype),
            if item.looping { "true" } else { "false" },
            dur,
        ));
        for (i, b) in item.rig.bones.iter().enumerate() {
            if i > 0 { out.push_str(", "); }
            out.push_str(&format!("{{{},{}}}", luau_str(&b.name), luau_str(b.parent.as_deref().unwrap_or(""))));
        }
        out.push_str("},\n    events = {");
        for (i, ev) in item.clip.events.iter().enumerate() {
            if i > 0 { out.push_str(", "); }
            out.push_str(&format!("{{{:.4},{},{}}}", ev.time.clamp(0.0, dur), luau_str(&ev.name), luau_str(&ev.arg)));
        }
        out.push_str("},\n    frames = {\n");
        for (ti, &t) in times.iter().enumerate() {
            let deltas = &all_deltas[ti];
            let (es_name, ed_name, _, _) = frame_roblox_easing(item.clip, t, default_ease);
            out.push_str(&format!("      {{{:.4}, {{", t));
            let mut first = true;
            for (bi, b) in item.rig.bones.iter().enumerate() {
                if b.name == "HumanoidRootPart" { continue; }
                let (tr, rot) = mf_delta_to_roblox_char(&deltas[bi].m);
                let q = mat3_to_quat(&rot);
                let has_pos = tr[0].abs() > 1e-4 || tr[1].abs() > 1e-4 || tr[2].abs() > 1e-4;
                let has_rot = (1.0 - q[3].abs()) > 1e-5;
                if !has_pos && !has_rot { continue; }
                if !first { out.push_str(", "); }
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
        out.push_str("    },\n  },\n");
    }

    out.push_str("}\n\n");
    out.push_str(BUNDLE_RUNTIME_LUAU);
    out
}

const BUNDLE_RUNTIME_LUAU: &str = r#"local R6_ROOT = CFrame.new(0, 0, 0, -1, 0, 0, 0, 0, 1, 0, 1, 0)
local R6_R    = CFrame.new(0, 0, 0,  0, 0, 1, 0, 1, 0, -1, 0, 0)
local R6_L    = CFrame.new(0, 0, 0,  0, 0, -1, 0, 1, 0, 1, 0, 0)
local R6_C0_ROT = {
    ["Torso"] = R6_ROOT, ["Head"] = R6_ROOT,
    ["Right Arm"] = R6_R, ["Right Leg"] = R6_R,
    ["Left Arm"] = R6_L, ["Left Leg"] = R6_L,
}
local R15_C0_ROT = {
    ["LowerTorso"] = CFrame.identity, ["UpperTorso"] = CFrame.identity, ["Head"] = CFrame.identity,
    ["LeftUpperArm"] = CFrame.identity, ["LeftLowerArm"] = CFrame.identity, ["LeftHand"] = CFrame.identity,
    ["RightUpperArm"] = CFrame.identity, ["RightLowerArm"] = CFrame.identity, ["RightHand"] = CFrame.identity,
    ["LeftUpperLeg"] = CFrame.identity, ["LeftLowerLeg"] = CFrame.identity, ["LeftFoot"] = CFrame.identity,
    ["RightUpperLeg"] = CFrame.identity, ["RightLowerLeg"] = CFrame.identity, ["RightFoot"] = CFrame.identity,
}

local function ensureFolder(root, path)
    local cur = root
    for _, seg in ipairs(string.split(string.gsub(path, "/", "."), ".")) do
        if seg ~= "" then
            local nxt = cur:FindFirstChild(seg)
            if not nxt then
                nxt = Instance.new("Folder")
                nxt.Name = seg
                nxt.Parent = cur
            end
            cur = nxt
        end
    end
    return cur
end

local function toCharCF(d)
    if #d == 7 then return CFrame.new(d[1], d[2], d[3], d[4], d[5], d[6], d[7]) end
    return CFrame.new(0, 0, 0, d[1], d[2], d[3], d[4])
end

local function resolveEaseStyle(name)
    if name == "Constant" then return Enum.PoseEasingStyle.Constant end
    if name == "Elastic" then return Enum.PoseEasingStyle.Elastic end
    if name == "Cubic" then return Enum.PoseEasingStyle.Cubic end
    if name == "Bounce" then return Enum.PoseEasingStyle.Bounce end
    return Enum.PoseEasingStyle.Linear
end

local function resolveEaseDir(name)
    if name == "In" then return Enum.PoseEasingDirection.In end
    if name == "Out" then return Enum.PoseEasingDirection.Out end
    return Enum.PoseEasingDirection.InOut
end

local destContainer = ensureFolder(ReplicatedStorage, DEST_FOLDER)
local mirrorContainer = MIRROR_SERVER and ensureFolder(ServerStorage, MIRROR_FOLDER) or nil

local installed = {}
for _, spec in ipairs(CLIPS) do
    local childrenOf, hasParent, allParts = {}, {}, {}
    for _, entry in ipairs(spec.hierarchy) do
        local bn, pn = entry[1], entry[2]
        allParts[bn] = true
        if pn ~= "" then
            hasParent[bn] = true
            allParts[pn] = true
            childrenOf[pn] = childrenOf[pn] or {}
            table.insert(childrenOf[pn], bn)
        end
    end
    local rootName = "HumanoidRootPart"
    if not allParts[rootName] then
        for pname in pairs(allParts) do
            if not hasParent[pname] then rootName = pname break end
        end
    end

    local old = destContainer:FindFirstChild(spec.name)
    if old then old:Destroy() end

    local kfs = Instance.new("KeyframeSequence")
    kfs.Name = spec.name
    kfs.Loop = spec.looped
    kfs.Priority = Enum.AnimationPriority.Action4
    kfs:SetAttribute("MeshForgeDuration", spec.duration)
    kfs.Parent = destContainer

    local c0Table = spec.rig_type == "r6" and R6_C0_ROT or (spec.rig_type == "r15" and R15_C0_ROT or nil)

    local function buildPose(partName, boneMap, esStyle, esDir, parentInst)
        local pose = Instance.new("Pose")
        pose.Name = partName
        local d = boneMap[partName]
        if d and partName ~= "HumanoidRootPart" then
            local charCF = toCharCF(d)
            local rc0 = c0Table and c0Table[partName] or nil
            pose.CFrame = rc0 and (rc0:Inverse() * charCF * rc0) or charCF
            pose.Weight = 1
        else
            pose.CFrame = CFrame.identity
            pose.Weight = 0
        end
        pose.EasingStyle = esStyle
        pose.EasingDirection = esDir
        pose.Parent = parentInst
        local kids = childrenOf[partName]
        if kids then
            for _, cname in ipairs(kids) do
                buildPose(cname, boneMap, esStyle, esDir, pose)
            end
        end
    end

    for _, fr in ipairs(spec.frames) do
        local t, boneMap = fr[1], fr[2]
        local esStyle = resolveEaseStyle(fr[3] or "Cubic")
        local esDir = resolveEaseDir(fr[4] or "InOut")
        local kf = Instance.new("Keyframe")
        kf.Name = "Keyframe"
        kf.Time = t
        kf.Parent = kfs
        buildPose(rootName, boneMap, esStyle, esDir, kf)
        for _, ev in ipairs(spec.events) do
            if math.abs(ev[1] - t) < 0.002 then
                local mk = Instance.new("KeyframeMarker")
                mk.Name = ev[2]
                mk.Value = ev[3]
                mk.Parent = kf
            end
        end
    end

    if mirrorContainer then
        local oldM = mirrorContainer:FindFirstChild(spec.name)
        if oldM then oldM:Destroy() end
        local clone = kfs:Clone()
        clone.Parent = mirrorContainer
    end
    table.insert(installed, spec.name)
end

print(string.format(
    "MESHFORGE BATCH ANIM IMPORT OK -> %d clips installed in %s%s (%s)",
    #installed,
    destContainer:GetFullName(),
    mirrorContainer and (" + " .. mirrorContainer:GetFullName()) or "",
    table.concat(installed, ", ")
))
"#;
