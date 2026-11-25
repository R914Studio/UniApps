-- UniTV's picture script for mpv: NVIDIA RTX Video Super Resolution (AI
-- upscaling), RTX Video HDR and deinterlacing, all on the graphics card
-- through Direct3D 11's video processor (mpv's d3d11vpp filter).
--
-- The filter needs to know how much to enlarge each stream, which depends on
-- the stream's height, so it's worked out here whenever a stream starts.
-- UniTV starts mpv with --script-opts=unitv-...=... and changes settings
-- live with:  script-message unitv-picture <vsr> <hdr> <deint> <target>
--   vsr, hdr, deint: "yes" / "no"; target: output height in pixels (max 2160).

local opts = { vsr = false, hdr = false, deint = true, target = 1440 }
require("mp.options").read_options(opts, "unitv")

local applied = nil

local function yes(v)
    return v == true or v == "yes"
end

local function apply()
    local h = mp.get_property_number("video-dec-params/h", 0)
    local hw = mp.get_property("hwdec-current", "no")
    local vf, deinterlace = "", "no"
    if hw == "d3d11va" then
        local parts = {}
        if yes(opts.deint) then
            table.insert(parts, "deint=yes:interlaced-only=yes:mode=adaptive")
        end
        local target = math.min(tonumber(opts.target) or 1440, 2160)
        if yes(opts.vsr) and h > 0 and h < target then
            table.insert(parts, string.format("scale=%.4f:scaling-mode=nvidia", target / h))
        end
        if yes(opts.hdr) then
            table.insert(parts, "nvidia-true-hdr=yes")
        end
        if #parts > 0 then
            vf = "@unitv:d3d11vpp=" .. table.concat(parts, ":")
        end
    elseif yes(opts.deint) then
        -- Decoding on the CPU (or another way): mpv picks a deinterlacer.
        deinterlace = "auto"
    end
    local key = vf .. "|" .. deinterlace
    if key == applied then
        return
    end
    applied = key
    mp.set_property("deinterlace", deinterlace)
    if vf == "" then
        mp.command("vf remove @unitv")
    else
        mp.set_property("vf", vf)
    end
    mp.msg.info("picture: " .. (vf ~= "" and vf or "no d3d11vpp") .. ", deinterlace=" .. deinterlace)
end

mp.observe_property("video-dec-params/h", "number", apply)
mp.observe_property("hwdec-current", "string", apply)

mp.register_script_message("unitv-picture", function(vsr, hdr, deint, target)
    opts.vsr, opts.hdr, opts.deint = vsr, hdr, deint
    opts.target = tonumber(target) or opts.target
    apply()
end)
