// Compact `--!strict` Roblox Luau runtime embedded by `roblox_skill.rs`.

pub(super) const SKILL_RUNTIME_LUAU: &str = r##"export type PlayOptions = { scale: number?, originMode: ("hrp" | "feet")?, animationId: string?, animationIds: {[string]: string}?, sfxVolume: number?, onMarker: ((name: string, arg: string) -> ())? }
local R6_ROOT, R6_R, R6_L = CFrame.new(0, 0, 0, -1, 0, 0, 0, 0, 1, 0, 1, 0), CFrame.new(0, 0, 0, 0, 0, 1, 0, 1, 0, -1, 0, 0), CFrame.new(0, 0, 0, 0, 0, -1, 0, 1, 0, 1, 0, 0)
local R6_C0_ROT: {[string]: CFrame} = { ["Torso"] = R6_ROOT, ["Head"] = R6_ROOT, ["Right Arm"] = R6_R, ["Right Leg"] = R6_R, ["Left Arm"] = R6_L, ["Left Leg"] = R6_L }
local function evalEase(e: string, u: number): number
	local x = math.clamp(u, 0, 1)
	if e == "step" or e == "constant" then return x < 1 and 0 or 1
	elseif e == "quad_in" then return x * x elseif e == "quad_out" then return 1 - (1 - x) * (1 - x)
	elseif e == "quad_in_out" then return x < 0.5 and 2 * x * x or 1 - (-2 * x + 2) ^ 2 / 2
	elseif e == "expo_in" then return x <= 0 and 0 or 2 ^ (10 * x - 10)
	elseif e == "expo_out" then return x >= 1 and 1 or 1 - 2 ^ (-10 * x)
	elseif e == "expo_in_out" then return (x <= 0 or x >= 1) and x or (x < 0.5 and 2 ^ (20 * x - 10) / 2 or (2 - 2 ^ (-20 * x + 10)) / 2)
	elseif e == "back_out" then local c = 1.70158; return 1 + (c + 1) * (x - 1) ^ 3 + c * (x - 1) ^ 2
	elseif e == "back_in" then local c = 1.70158; return (c + 1) * x ^ 3 - c * x ^ 2
	elseif e == "elastic" or e == "elastic_out" then return (x <= 0 or x >= 1) and x or 2 ^ (-10 * x) * math.sin((x * 10 - 0.75) * (2 * math.pi / 3)) + 1
	elseif e == "snap" or e == "ease_out" then return 1 - (1 - x) ^ 3 elseif e == "ease_in" then return x * x * x
	elseif e == "smooth" or e == "cubic_in_out" or e == "spline" then return x * x * (3 - 2 * x) end
	return x
end
local function sampleV3(keys: {any}?, t: number, fb: Vector3): Vector3
	if not keys or #keys == 0 then return fb end; if #keys == 1 or t <= keys[1].t then return keys[1].v end
	local last = keys[#keys]; if t >= last.t then return last.v end
	for i = 1, #keys - 1 do
		local a, b = keys[i], keys[i + 1]
		if t >= a.t and t <= b.t then local ez = (a.e and a.e ~= "smooth") and a.e or (b.e or "smooth"); return a.v:Lerp(b.v, evalEase(ez, (t - a.t) / math.max(b.t - a.t, 1e-4))) end
	end; return last.v
end
local function sampleNum(keys: {any}?, t: number, fb: number): number
	if not keys or #keys == 0 then return fb end; if #keys == 1 or t <= keys[1].t then return keys[1].v end
	local last = keys[#keys]; if t >= last.t then return last.v end
	for i = 1, #keys - 1 do
		local a, b = keys[i], keys[i + 1]
		if t >= a.t and t <= b.t then local ez = (a.e and a.e ~= "smooth") and a.e or (b.e or "smooth"); return a.v + (b.v - a.v) * evalEase(ez, (t - a.t) / math.max(b.t - a.t, 1e-4)) end
	end; return last.v
end
local function hexColor(hex: string): Color3 local c = string.gsub(hex or "", "#", ""); return #c == 6 and Color3.fromRGB(tonumber(string.sub(c, 1, 2), 16) or 255, tonumber(string.sub(c, 3, 4), 16) or 255, tonumber(string.sub(c, 5, 6), 16) or 255) or Color3.new(1, 1, 1) end
local function fbLayout(fb: string?): Enum.ParticleFlipbookLayout return fb == "2x2" and Enum.ParticleFlipbookLayout.Grid2x2 or fb == "4x4" and Enum.ParticleFlipbookLayout.Grid4x4 or fb == "8x8" and Enum.ParticleFlipbookLayout.Grid8x8 or Enum.ParticleFlipbookLayout.None end
local function triggerImpact(arg: string)
	local p = string.split(arg or "", ","); local mode = string.lower(p[1] or "#ffffff"); local dur = tonumber(p[2]) or tonumber(string.match(arg or "", "dur=([%d%.]+)")) or 0.065
	local cc = Instance.new("ColorCorrectionEffect"); cc.Name = "MFImpactFrame"
	if mode == "invert" then cc.Contrast = -2.0; cc.Saturation = -1.0; cc.Brightness = 0.05; cc.TintColor = Color3.new(1, 1, 1)
	elseif mode == "bw" then cc.Contrast = 2.0; cc.Saturation = -1.0; cc.Brightness = 0.14; cc.TintColor = Color3.new(1, 1, 1)
	else cc.Contrast = 1.65; cc.Saturation = -0.85; cc.Brightness = 0.12; cc.TintColor = hexColor(p[1] or "#ffffff") end
	cc.Parent = Lighting; task.delay(math.clamp(dur, 0.016, 0.5), function() if cc.Parent then cc:Destroy() end end)
end
local function triggerFov(arg: string)
	local cam = workspace.CurrentCamera; if not cam then return end; local p = string.split(arg, ","); local fov, d, e = math.clamp(tonumber(p[1]) or 70, 15, 120), math.clamp(tonumber(p[2]) or 0.12, 0.02, 2.0), p[3] or "expo_out"
	local st = (string.find(e, "expo") and Enum.EasingStyle.Exponential) or (string.find(e, "back") and Enum.EasingStyle.Back) or (string.find(e, "quad") and Enum.EasingStyle.Quad) or Enum.EasingStyle.Cubic
	TweenService:Create(cam, TweenInfo.new(d, st, (string.find(e, "in_out") and Enum.EasingDirection.InOut) or (string.find(e, "in") and Enum.EasingDirection.In) or Enum.EasingDirection.Out), { FieldOfView = fov }):Play()
end
local POSE_STYLE: {[string]: Enum.PoseEasingStyle} = { Linear = Enum.PoseEasingStyle.Linear, Constant = Enum.PoseEasingStyle.Constant, Cubic = Enum.PoseEasingStyle.Cubic, CubicV2 = Enum.PoseEasingStyle.CubicV2, Bounce = Enum.PoseEasingStyle.Bounce, Elastic = Enum.PoseEasingStyle.Elastic }
local POSE_DIR: {[string]: Enum.PoseEasingDirection} = { In = Enum.PoseEasingDirection.In, Out = Enum.PoseEasingDirection.Out, InOut = Enum.PoseEasingDirection.InOut }
local BONE_ALIASES: {[string]: {string}} = {
	["Torso"] = { "Torso", "LowerTorso", "UpperTorso", "hips", "mixamorig:Hips" }, ["LowerTorso"] = { "LowerTorso", "Torso", "hips", "mixamorig:Hips" }, ["UpperTorso"] = { "UpperTorso", "chest", "spine", "mixamorig:Spine2", "mixamorig:Spine" }, ["Head"] = { "Head", "head", "mixamorig:Head" },
	["Left Arm"] = { "Left Arm", "LeftUpperArm", "upper_arm_l", "mixamorig:LeftArm" }, ["Right Arm"] = { "Right Arm", "RightUpperArm", "upper_arm_r", "mixamorig:RightArm" }, ["Left Leg"] = { "Left Leg", "LeftUpperLeg", "thigh_l", "mixamorig:LeftUpLeg" }, ["Right Leg"] = { "Right Leg", "RightUpperLeg", "thigh_r", "mixamorig:RightUpLeg" },
	["LeftUpperArm"] = { "LeftUpperArm", "Left Arm", "upper_arm_l", "mixamorig:LeftArm" }, ["LeftLowerArm"] = { "LeftLowerArm", "lower_arm_l", "mixamorig:LeftForeArm" }, ["LeftHand"] = { "LeftHand", "hand_l", "mixamorig:LeftHand" },
	["RightUpperArm"] = { "RightUpperArm", "Right Arm", "upper_arm_r", "mixamorig:RightArm" }, ["RightLowerArm"] = { "RightLowerArm", "lower_arm_r", "mixamorig:RightForeArm" }, ["RightHand"] = { "RightHand", "hand_r", "mixamorig:RightHand" },
	["LeftUpperLeg"] = { "LeftUpperLeg", "Left Leg", "thigh_l", "mixamorig:LeftUpLeg" }, ["LeftLowerLeg"] = { "LeftLowerLeg", "shin_l", "mixamorig:LeftLeg" }, ["LeftFoot"] = { "LeftFoot", "foot_l", "mixamorig:LeftFoot" },
	["RightUpperLeg"] = { "RightUpperLeg", "Right Leg", "thigh_r", "mixamorig:RightUpLeg" }, ["RightLowerLeg"] = { "RightLowerLeg", "shin_r", "mixamorig:RightLeg" }, ["RightFoot"] = { "RightFoot", "foot_r", "mixamorig:RightFoot" },
}
local function lookupBoneDelta(pn: string, bm: any): any if bm[pn] then return bm[pn] end; local al = BONE_ALIASES[pn]; if al then for _, c in ipairs(al) do if bm[c] then return bm[c] end end end; return nil end
local Skill: any, animHashCache: {[string]: string} = { AnimationIds = {} :: {[string]: string} }, {}
local function playAnim(character: Model, opts: PlayOptions?)
	if not ANIM_DATA then return nil end; local ctrl = character:FindFirstChildOfClass("Humanoid") or character:FindFirstChildOfClass("AnimationController")
	local animator = ctrl and (ctrl:FindFirstChildOfClass("Animator") or Instance.new("Animator", ctrl)) or nil; if not animator then return nil end
	local targetSig = (ctrl and ctrl:IsA("Humanoid") and ctrl.RigType == Enum.HumanoidRigType.R6) and "r6" or (character:FindFirstChild("UpperTorso") and "r15" or (ANIM_DATA.rig_type or "custom"))
	local animName = ANIM_DATA.name or SKILL_NAME; local key = animName .. ":" .. targetSig; local ot, mt = opts and opts.animationIds, Skill.AnimationIds
	local ov = (opts and opts.animationId) or (ot and (ot[key] or ot[animName] or ot[SKILL_NAME])) or (type(mt) == "table" and (mt[key] or mt[animName] or mt[SKILL_NAME]) or nil)
	local hashId: string? = (type(ov) == "string" and #ov > 0) and ov or animHashCache[key]
	if not hashId then
		local kfs = Instance.new("KeyframeSequence"); kfs.Name = animName; kfs.Loop = false; kfs.Priority = Enum.AnimationPriority.Action4
		local kids: {[string]: {string}}, motors: {[string]: Motor6D}, allP: {[string]: boolean}, hasP: {[string]: boolean} = {}, {}, {}, {}
		for _, inst in ipairs(character:GetDescendants()) do
			if inst:IsA("Motor6D") and inst.Part0 and inst.Part1 then local p0, p1 = inst.Part0.Name, inst.Part1.Name; motors[p1] = inst; hasP[p1] = true; allP[p0] = true; allP[p1] = true; kids[p0] = kids[p0] or {}; table.insert(kids[p0], p1)
			elseif inst:IsA("Bone") and inst.Parent and (inst.Parent:IsA("Bone") or inst.Parent:IsA("BasePart")) then local p0, p1 = inst.Parent.Name, inst.Name; hasP[p1] = true; allP[p0] = true; allP[p1] = true; kids[p0] = kids[p0] or {}; table.insert(kids[p0], p1) end
		end
		local rootName = "HumanoidRootPart"
		if next(allP) == nil then for _, h in ipairs(ANIM_DATA.hierarchy) do allP[h[1]] = true; if h[2] ~= "" then hasP[h[1]] = true; kids[h[2]] = kids[h[2]] or {}; table.insert(kids[h[2]], h[1]) else rootName = h[1] end end
		elseif not allP[rootName] then for pname in pairs(allP) do if not hasP[pname] then rootName = pname; break end end end
		local c0 = targetSig == "r6" and R6_C0_ROT or nil
		local function build(pn: string, bm: any, par: Instance, es: Enum.PoseEasingStyle, ed: Enum.PoseEasingDirection)
			local pose = Instance.new("Pose"); pose.Name = pn; pose.EasingStyle = es; pose.EasingDirection = ed; local d = lookupBoneDelta(pn, bm)
			if d and pn ~= "HumanoidRootPart" then
				local cf = #d == 7 and CFrame.new(d[1], d[2], d[3], d[4], d[5], d[6], d[7]) or CFrame.new(0, 0, 0, d[1], d[2], d[3], d[4])
				local m = motors[pn]; local rc = m and m.C0.Rotation or (c0 and c0[pn] or nil); pose.CFrame = rc and (rc:Inverse() * cf * rc) or cf; pose.Weight = 1
			else pose.CFrame = CFrame.identity; pose.Weight = 0 end
			pose.Parent = par; if kids[pn] then for _, cn in ipairs(kids[pn]) do build(cn, bm, pose, es, ed) end end
		end
		for _, fr in ipairs(ANIM_DATA.frames) do local kf = Instance.new("Keyframe"); kf.Time = fr[1]; kf.Parent = kfs; build(rootName, fr[2], kf, POSE_STYLE[fr[3] or ""] or Enum.PoseEasingStyle.Cubic, POSE_DIR[fr[4] or ""] or Enum.PoseEasingDirection.InOut) end
		local ok, id = pcall(function() return AnimationClipProvider:RegisterAnimationClip(kfs) end); if ok and type(id) == "string" and #id > 0 then hashId = id; animHashCache[key] = id end
	end
	if hashId then local anim = Instance.new("Animation"); anim.AnimationId = hashId; local ok, tr = pcall(function() return animator:LoadAnimation(anim) end); if ok and tr then tr.Priority = Enum.AnimationPriority.Action4; tr:Play(0.05); return tr end end; return nil
end
function Skill.Play(character: Model?, originCF: CFrame?, targetPos: Vector3?, opts: PlayOptions?)
	local sc, mode = (opts and opts.scale) or 1.0, (opts and opts.originMode) or DEFAULT_ORIGIN_MODE
	local hrp = character and (character:FindFirstChild("HumanoidRootPart") :: BasePart?) or nil
	local hum = character and character:FindFirstChildOfClass("Humanoid") or nil
	local rootCF = originCF or (hrp and hrp.CFrame) or (character and character:GetPivot()) or CFrame.new(0, 3, 0)
	if mode == "hrp" and hrp and hum then rootCF = rootCF - Vector3.new(0, hrp.Size.Y * 0.5 + hum.HipHeight, 0) end
	if targetPos then local lk = Vector3.new(targetPos.X, rootCF.Position.Y, targetPos.Z); if (lk - rootCF.Position).Magnitude > 0.1 then rootCF = CFrame.lookAt(rootCF.Position, lk) end end
	local folder = Instance.new("Folder"); folder.Name = "MFSkill_" .. SKILL_NAME; folder.Parent = workspace
	local cam0 = workspace.CurrentCamera; local baseFov = cam0 and cam0.FieldOfView or 70; local usedFov = false
	local shakeAmp, shakeStart, shakeDur = 0, 0, 0
	local animTrack, items, cleanups = character and playAnim(character, opts) or nil, {} :: {any}, {} :: {Instance}
	local function track(inst: Instance) table.insert(cleanups, inst); return inst end
	local function findBone(n: string?): BasePart? if character and n and n ~= "" then local f = character:FindFirstChild(n, true); if f and f:IsA("BasePart") then return f end end; return nil end
	local function mkAnchor(n: string, cf: CFrame): Part local p = Instance.new("Part"); p.Name = n; p.Anchored = true; p.CanCollide = false; p.CanQuery = false; p.CanTouch = false; p.Transparency = 1; p.Size = Vector3.new(0.2, 0.2, 0.2); p.CFrame = cf; p.Parent = folder; return p end
	for _, sp in ipairs(VFX_OBJECTS) do
		local host = findBone(sp.attach); local anchor = mkAnchor(sp.id, (host and host.CFrame or rootCF) * CFrame.new((sp.pos or Vector3.zero) * sc))
		local livePar: BasePart = host or anchor; local it: any = { sp = sp, host = host, anchor = anchor, emitted = false }
		local isAdd, col, op0, w0, w1 = (sp.blend or "add") == "add", sp.color or Color3.new(1, 1, 1), sp.opacity or 0.92, (sp.w0 or 1.2) * sc, (sp.w1 or 0.18) * sc
		if sp.kind == "vfx_beam" or sp.kind == "vfx_ribbon" then
			local par = (sp.kind == "vfx_ribbon" and (sp.orbit_speed or 0) ~= 0) and anchor or livePar; local off = par == host and (sp.pos or Vector3.zero) or Vector3.zero
			local a0, a1 = Instance.new("Attachment"), Instance.new("Attachment"); a0.Position = ((sp.a0 or Vector3.zero) + off) * sc; a1.Position = ((sp.a1 or Vector3.new(0, 0, -8.5)) + off) * sc; a0.Parent = par; a1.Parent = par; if par == host then track(a0); track(a1) end
			local bm = Instance.new("Beam"); bm.Attachment0 = a0; bm.Attachment1 = a1; bm.CurveSize0 = (sp.curve0 or 0) * sc; bm.CurveSize1 = (sp.curve1 or 0) * sc; bm.Width0 = w0; bm.Width1 = sp.kind == "vfx_ribbon" and (w0 * (sp.taper or 0.15)) or w1
			bm.Texture = sp.tex or ""; bm.TextureSpeed = sp.tex_speed or 1.5; bm.Color = ColorSequence.new(col); bm.LightEmission = isAdd and 1 or 0; bm.Transparency = NumberSequence.new(1 - op0); bm.FaceCamera = true; bm.Parent = folder; it.beam = bm
		elseif sp.kind == "vfx_trail" then
			local par = (not sp.orbit and host) or anchor; local a0, a1 = Instance.new("Attachment"), Instance.new("Attachment"); a0.Position = Vector3.new(0, w0 * 0.5, 0); a1.Position = Vector3.new(0, -w0 * 0.5, 0); a0.Parent = par; a1.Parent = par; if par == host then track(a0); track(a1) end
			local tr = Instance.new("Trail"); tr.Attachment0 = a0; tr.Attachment1 = a1; tr.Lifetime = sp.life or 0.45; tr.Color = ColorSequence.new(col); tr.LightEmission = isAdd and 1 or 0; tr.Texture = sp.tex or ""
			tr.WidthScale = NumberSequence.new({ NumberSequenceKeypoint.new(0, 1), NumberSequenceKeypoint.new(1, math.clamp(w1 / math.max(w0, 0.01), 0.02, 1)) }); tr.Transparency = NumberSequence.new({ NumberSequenceKeypoint.new(0, 1 - op0), NumberSequenceKeypoint.new(1, 1) }); tr.Parent = folder; it.trail = tr
		elseif sp.kind == "vfx_lightning" then
			local nodes, bms, p0, p1 = {} :: {Attachment}, {} :: {Beam}, (sp.a0 or Vector3.zero) * sc, (sp.a1 or Vector3.new(0, 0, -8.5)) * sc
			for i = 0, 6 do local a = Instance.new("Attachment"); a.Position = p0:Lerp(p1, i / 6); a.Parent = livePar; if livePar == host then track(a) end; table.insert(nodes, a) end
			for i = 1, 6 do local bm = Instance.new("Beam"); bm.Attachment0 = nodes[i]; bm.Attachment1 = nodes[i + 1]; bm.Width0 = w0; bm.Width1 = w0 * 0.8; bm.Color = ColorSequence.new(col, Color3.new(1, 1, 1)); bm.LightEmission = 1; bm.Texture = sp.tex or ""; bm.FaceCamera = true; bm.Parent = folder; table.insert(bms, bm) end
			it.boltNodes = nodes; it.boltBeams = bms; it.lastTick = -1
		elseif sp.kind == "vfx_burst" then
			local att = Instance.new("Attachment"); att.Position = (livePar == host and (sp.pos or Vector3.zero) or Vector3.zero) * sc; att.Parent = livePar; if livePar == host then track(att) end
			local pe = Instance.new("ParticleEmitter"); pe.Name = sp.id; pe.Color = ColorSequence.new(col); pe.Size = NumberSequence.new(w0 * 0.5, 0); pe.Lifetime = NumberRange.new((sp.life or 0.45) * 0.65, sp.life or 0.45)
			local spd, spr = (sp.speed or 14) * sc, sp.spread or 45; pe.Speed = NumberRange.new(spd * 0.65, spd); pe.SpreadAngle = Vector2.new(spr, spr); pe.LightEmission = isAdd and 1 or 0; pe.Rate = 0; if sp.vel_par ~= false then pe.Orientation = Enum.ParticleOrientation.VelocityParallel end
			if sp.tex and sp.tex ~= "" then pe.Texture = sp.tex end; if sp.fb then pe.FlipbookLayout = fbLayout(sp.fb); pe.FlipbookMode = Enum.ParticleFlipbookMode.OneShot end; pe.Parent = att; it.burst = pe
		elseif sp.kind == "vfx_orb" then
			local r = (sp.orb_r or 1.5) * sc
			local core = Instance.new("Part"); core.Name = sp.id .. "_Core"; core.Shape = Enum.PartType.Ball; core.Material = Enum.Material.Neon; core.Color = col; core.Anchored = true; core.CanCollide = false; core.Size = Vector3.one * (r * 2); core.CFrame = anchor.CFrame; core.Parent = folder
			local halo = Instance.new("Part"); halo.Name = sp.id .. "_Halo"; halo.Shape = Enum.PartType.Ball; halo.Material = Enum.Material.ForceField; halo.Color = col; halo.Transparency = 0.25; halo.Anchored = true; halo.CanCollide = false; halo.Size = Vector3.one * (r * (sp.orb_halo or 1.42) * 2); halo.CFrame = anchor.CFrame; halo.Parent = folder
			local lt = Instance.new("PointLight"); lt.Color = col; lt.Brightness = 2.6; lt.Range = r * 6; lt.Parent = core; it.core = core; it.halo = halo; it.light = lt
		elseif sp.kind == "vfx_ring" then
			local hasTex = sp.tex and sp.tex ~= ""; local ring = Instance.new("Part"); ring.Name = sp.id .. "_Ring"; ring.Shape = Enum.PartType.Cylinder; ring.Material = isAdd and Enum.Material.Neon or Enum.Material.SmoothPlastic; ring.Color = col; ring.Transparency = hasTex and 1 or (1 - op0); ring.Anchored = true; ring.CanCollide = false; ring.CFrame = anchor.CFrame; ring.Parent = folder
			if hasTex then local decs: {Decal} = {}; for _, f in ipairs({ Enum.NormalId.Right, Enum.NormalId.Left }) do local d = Instance.new("Decal"); d.Texture = sp.tex; d.Color3 = col; d.Transparency = 1 - op0; d.Face = f; d.Parent = ring; table.insert(decs, d) end; it.ringDecals = decs end; it.ring = ring
		elseif sp.kind == "vfx_debris" then it.debrisSpawned = false; it.debris = {}
		elseif sp.kind == "vfx_ground_crack" then
			local cr = Instance.new("Part"); cr.Name = sp.id .. "_Crack"; cr.Anchored = true; cr.CanCollide = false; cr.Color = col; cr.Material = Enum.Material.Neon; cr.Transparency = (sp.tex and sp.tex ~= "") and 1 or (1 - op0); cr.Size = Vector3.new((sp.r or 6) * 2 * sc, 0.12 * sc, (sp.r or 6) * 2 * sc); cr.CFrame = rootCF * CFrame.new(0, 0.06 * sc, 0); cr.Parent = folder
			if sp.tex and sp.tex ~= "" then local d = Instance.new("Decal"); d.Texture = sp.tex; d.Color3 = col; d.Transparency = 1 - op0; d.Face = Enum.NormalId.Top; d.Parent = cr; it.crackDecal = d end; local gl = Instance.new("PointLight"); gl.Color = col; gl.Brightness = 2.2; gl.Range = (sp.r or 6) * 2.5 * sc; gl.Parent = cr; it.crack = cr; it.crackLight = gl
		elseif sp.kind == "vfx_mesh" or sp.kind == "vfx_mesh_slash" or sp.kind == "vfx_vortex_cone" or sp.kind == "vfx_dome" then
			local pt = Instance.new("Part"); pt.Name = sp.id .. "_Mesh"; pt.Anchored = true; pt.CanCollide = false; pt.Material = isAdd and Enum.Material.Neon or Enum.Material.ForceField; pt.Color = col; pt.Transparency = 1 - op0; pt.Size = Vector3.new((sp.r or 4) * 2 * sc, (sp.h or 4) * sc, (sp.r or 4) * 2 * sc); pt.CFrame = anchor.CFrame; pt.Parent = folder
			if sp.mesh_id and sp.mesh_id ~= "" then local sm = Instance.new("SpecialMesh"); sm.MeshType = Enum.MeshType.FileMesh; sm.MeshId = sp.mesh_id; if sp.tex and sp.tex ~= "" then sm.TextureId = sp.tex end; sm.Parent = pt; it.sMesh = sm elseif sp.kind == "vfx_dome" then pt.Shape = Enum.PartType.Ball end
			if sp.tex and sp.tex ~= "" and not it.sMesh then local tx = Instance.new("Texture"); tx.Texture = sp.tex; tx.Color3 = col; tx.Face = Enum.NormalId.Front; tx.Parent = pt; it.scrollTex = tx end; it.vfxMesh = pt
		else local pt = Instance.new("Part"); pt.Name = sp.id .. "_Vfx"; pt.Shape = sp.kind == "vfx_sphere" and Enum.PartType.Ball or Enum.PartType.Block; pt.Material = isAdd and Enum.Material.Neon or Enum.Material.SmoothPlastic; pt.Color = col; pt.Transparency = 1 - op0; pt.Anchored = true; pt.CanCollide = false; pt.Size = Vector3.new(2, 2, 2) * sc; pt.CFrame = anchor.CFrame; pt.Parent = folder; it.part = pt end
		table.insert(items, it)
	end
	for _, em in ipairs(VFX_EMITTERS) do
		local host = findBone(em.attach); local p: Instance = host or mkAnchor("Em_" .. em.id, rootCF * CFrame.new(em.pos * sc))
		local pe = Instance.new("ParticleEmitter"); pe.Name = em.id; pe.Color = ColorSequence.new(em.c1, em.c2); pe.Size = NumberSequence.new(em.size0 * sc, em.size1 * sc); pe.Lifetime = NumberRange.new(em.life * 0.8, em.life); pe.Speed = NumberRange.new(em.speed * 0.7 * sc, em.speed * sc); pe.LightEmission = em.blend == "add" and 1 or 0
		if em.tex ~= "" then pe.Texture = em.tex end; pe.Rate = em.interval > 0.01 and 0 or math.max(em.count / math.max(em.life, 0.2), 12); pe.Parent = p; if host then track(pe) end; if em.interval > 0.01 then pe:Emit(em.count) end
	end
	local fired: {[number]: boolean} = {}; local elapsed = 0; local conn: RBXScriptConnection? = nil
	local function stop()
		if conn then conn:Disconnect(); conn = nil end; if animTrack then pcall(function() animTrack:Stop(0.1) end) end; if hum then hum.CameraOffset = Vector3.zero end
		if usedFov and workspace.CurrentCamera then TweenService:Create(workspace.CurrentCamera, TweenInfo.new(0.18, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), { FieldOfView = baseFov }):Play() end
		for _, c in ipairs(cleanups) do if c and c.Parent then c:Destroy() end end; if folder and folder.Parent then folder:Destroy() end
	end
	conn = RunService.Heartbeat:Connect(function(dt: number)
		elapsed += dt; if elapsed > DURATION + 0.15 then stop(); return end
		for idx, ev in ipairs(TIMELINE_EVENTS) do
			if not fired[idx] and elapsed >= ev.t then
				fired[idx] = true
				if ev.name == "impact_frame" then triggerImpact(ev.arg) elseif ev.name == "cam_fov" then usedFov = true; triggerFov(ev.arg)
				elseif ev.name == "hitstop" and animTrack then local p = string.split(ev.arg, ","); local hd, hs = tonumber(p[1]) or 0.06, tonumber(p[2]) or 0.05; animTrack:AdjustSpeed(hs); task.delay(hd, function() if animTrack and animTrack.IsPlaying then animTrack:AdjustSpeed(1) end end)
				elseif ev.name == "cam_shake" and hum then local p = string.split(ev.arg, ","); shakeAmp = tonumber(p[1]) or 0.35; shakeStart = elapsed; shakeDur = math.clamp(tonumber(p[2]) or 0.28, 0.05, 2.0)
				elseif ev.name == "play_sfx" or ev.name == "sfx" or ev.name == "sound" or string.sub(ev.name, 1, 4) == "sfx:" then
					local skey = string.sub(ev.name, 1, 4) == "sfx:" and string.sub(ev.name, 5) or (string.split(ev.arg, " ")[1] or ev.arg)
					local sid = (SKILL_AUDIO and SKILL_AUDIO[skey]) or (string.sub(ev.arg, 1, 13) == "rbxassetid://" and ev.arg or nil)
					if sid and sid ~= "" then local snd = Instance.new("Sound"); snd.Name = "SFX_" .. skey; snd.SoundId = sid; snd.Volume = (opts and opts.sfxVolume) or 0.9; snd.RollOffMaxDistance = 85; snd.Parent = hrp or folder; snd:Play(); Debris:AddItem(snd, 6) end end
				if opts and opts.onMarker then opts.onMarker(ev.name, ev.arg) end
			end
		end
		if hum and shakeDur > 0 then local u = (elapsed - shakeStart) / shakeDur; if u >= 1 then shakeDur = 0; hum.CameraOffset = Vector3.zero else local env = (1 - u) * (1 - u) * shakeAmp; hum.CameraOffset = Vector3.new((math.random() - 0.5) * 2 * env, (math.random() - 0.5) * 2 * env, 0) end end
		for _, it in ipairs(items) do
			local sp = it.sp; local baseCF = it.host and it.host.CFrame or rootCF
			local lp, lr, ls = sampleV3(sp.k_pos, elapsed, sp.pos or Vector3.zero) * sc, sampleV3(sp.k_rot, elapsed, sp.rot or Vector3.zero), sampleV3(sp.k_scale, elapsed, sp.scale or Vector3.one)
			local op, wMul, ei = math.clamp(sampleNum(sp.k_opacity, elapsed, sp.opacity or 0.92), 0, 1), sp.k_width and sampleNum(sp.k_width, elapsed, sp.w0 or 1.2) or nil, sp.k_intensity and sampleNum(sp.k_intensity, elapsed, sp.ei or 2.0) or (sp.ei or 2.0)
			local col = sp.color or Color3.new(1, 1, 1); if sp.k_color and #sp.k_color > 0 then local cv = sampleV3(sp.k_color, elapsed, Vector3.new(col.R, col.G, col.B)); col = Color3.new(math.clamp(cv.X, 0, 1), math.clamp(cv.Y, 0, 1), math.clamp(cv.Z, 0, 1)) end
			local worldCF = baseCF * CFrame.new(lp) * CFrame.Angles(math.rad(lr.X), math.rad(lr.Y) + (sp.orbit_speed or 0) * elapsed, math.rad(lr.Z))
			if sp.orbit then local ang, r = elapsed * sp.orbit.speed, sp.orbit.r * sc; worldCF = baseCF * CFrame.new(math.cos(ang) * r, math.sin(ang * 0.5) * sp.orbit.h * 0.5 * sc, math.sin(ang) * r) end
			it.anchor.CFrame = worldCF; local vis = op > 0.01
			if it.beam then
				it.beam.Enabled = vis; it.beam.Transparency = NumberSequence.new(1 - op); it.beam.Color = ColorSequence.new(col)
				if wMul then it.beam.Width0 = wMul * sc; it.beam.Width1 = wMul * (sp.kind == "vfx_ribbon" and (sp.taper or 0.15) or ((sp.w1 or 0.18) / math.max(sp.w0 or 1.2, 0.01))) * sc end
			elseif it.trail then it.trail.Enabled = vis; it.trail.Color = ColorSequence.new(col)
			elseif it.burst then if vis and not it.emitted then it.emitted = true; it.burst.Color = ColorSequence.new(col); it.burst:Emit(sp.count or 24) elseif not vis then it.emitted = false end
			elseif it.core and it.halo then
				local sAvg, r = (ls.X + ls.Y + ls.Z) / 3, (sp.orb_r or 1.5) * sc
				it.core.CFrame = worldCF; it.core.Size = Vector3.one * (r * 2 * sAvg); it.core.Color = col; it.core.Transparency = vis and (1 - op) or 1
				it.halo.CFrame = worldCF; it.halo.Size = Vector3.one * (r * (sp.orb_halo or 1.42) * 2 * sAvg); it.halo.Color = col; it.halo.Transparency = vis and math.clamp(1 - op * 0.75, 0.05, 1) or 1
				if it.light then it.light.Enabled = vis; it.light.Color = col; it.light.Brightness = ei * 1.3 end
			elseif it.ring then
				local ef, et = (sp.expand_from or 1.0) * sc, (sp.expand_to or 6.0) * sc; local rProg = math.clamp((elapsed - (sp.t0 or 0)) / math.max((sp.t1 or DURATION) - (sp.t0 or 0), 0.05), 0, 1); local rad, tilt = ef + (et - ef) * evalEase("expo_out", rProg), sp.tilt or Vector3.zero
				it.ring.CFrame = worldCF * CFrame.Angles(math.rad(tilt.X), math.rad(tilt.Y), math.rad(tilt.Z) + math.pi * 0.5); it.ring.Size = Vector3.new(0.18 * sc, rad * 2 * ls.X, rad * 2 * ls.Z); it.ring.Color = col
				if it.ringDecals then it.ring.Transparency = 1; for _, d in ipairs(it.ringDecals) do d.Color3 = col; d.Transparency = vis and (1 - op) or 1 end else it.ring.Transparency = vis and (1 - op) or 1 end
			elseif it.boltNodes then
				for _, bm in ipairs(it.boltBeams) do bm.Enabled = vis; bm.Transparency = NumberSequence.new(1 - op); bm.Color = ColorSequence.new(col, Color3.new(1, 1, 1)); if wMul then bm.Width0 = wMul * sc; bm.Width1 = wMul * 0.8 * sc end end
				local tk = math.floor(elapsed * (sp.flicker or 16))
				if vis and tk ~= it.lastTick then
					it.lastTick = tk; local n, j, p0, p1 = #it.boltNodes, (sp.jag or 0.78) * sc, (sp.a0 or Vector3.zero) * sc, (sp.a1 or Vector3.new(0, 0, -8.5)) * sc
					for i = 2, n - 1 do it.boltNodes[i].Position = p0:Lerp(p1, (i - 1) / (n - 1)) + Vector3.new((math.random() - 0.5) * j, (math.random() - 0.5) * j, (math.random() - 0.5) * j) end
				end
			elseif it.debris then
				if vis and not it.debrisSpawned then
					it.debrisSpawned = true; local cnt, spd, sz, rr = sp.count or 10, (sp.speed or 12) * sc, (sp.size or 0.6) * sc, (sp.r or 2) * sc
					for k = 1, cnt do local ang = (k / cnt) * math.pi * 2 + (math.random() - 0.5) * 0.4; local rk = Instance.new("Part"); rk.Material = Enum.Material.Slate; rk.Color = col; rk.Anchored = true; rk.CanCollide = false; rk.Size = Vector3.new(sz, sz * 0.7, sz * 0.9); rk.Parent = folder; table.insert(it.debris, { p = rk, t0 = elapsed, ox = math.cos(ang) * rr * 0.5, oz = math.sin(ang) * rr * 0.5, vx = math.cos(ang) * spd * (0.5 + math.random() * 0.6), vy = spd * (0.7 + math.random() * 0.6), vz = math.sin(ang) * spd * (0.5 + math.random() * 0.6) }) end
				end
				for _, d in ipairs(it.debris) do local dt2 = elapsed - d.t0; local y = math.max(0.3 * sc, d.vy * dt2 - 18 * sc * dt2 * dt2); d.p.CFrame = rootCF * CFrame.new(d.ox + d.vx * dt2, y, d.oz + d.vz * dt2) * CFrame.Angles(dt2 * 5, dt2 * 4, 0); d.p.Transparency = vis and (1 - op) or 1 end
			elseif it.crack then
				it.crack.CFrame = rootCF * CFrame.new(0, 0.06 * sc, 0); it.crack.Size = Vector3.new((sp.r or 6) * 2 * ls.X * sc, 0.12 * sc, (sp.r or 6) * 2 * ls.Z * sc); it.crack.Color = col
				if it.crackDecal then it.crack.Transparency = 1; it.crackDecal.Color3 = col; it.crackDecal.Transparency = vis and (1 - op) or 1 else it.crack.Transparency = vis and (1 - op) or 1 end; if it.crackLight then it.crackLight.Enabled = vis; it.crackLight.Color = col end
			elseif it.vfxMesh then
				it.vfxMesh.CFrame = worldCF; it.vfxMesh.Size = Vector3.new((sp.r or 4) * 2 * ls.X * sc, (sp.h or 4) * ls.Y * sc, (sp.r or 4) * 2 * ls.Z * sc); it.vfxMesh.Color = col; it.vfxMesh.Transparency = vis and (1 - op) or 1
				if it.scrollTex then it.scrollTex.OffsetStudsU = elapsed * (sp.uv_scroll or 1.8) * 4; it.scrollTex.Transparency = vis and (1 - op) or 1 end
			elseif it.part then it.part.CFrame = worldCF; it.part.Size = Vector3.new(2 * ls.X, 2 * ls.Y, 2 * ls.Z) * sc; it.part.Color = col; it.part.Transparency = vis and (1 - op) or 1 end
		end
	end)
	Debris:AddItem(folder, DURATION + 1.0); return { Stop = stop, Folder = folder }
end
"##;
