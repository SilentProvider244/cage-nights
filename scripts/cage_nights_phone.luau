--!strict
-- Cage Nights, SilentProvider244, GPL-3.0-or-later.
-- Crane in the phone: a contact of his own, and what he wrote can be read again in the messages. VISE keeps both apart
-- from the save of the game. The mod hands over what he wrote, this script puts it into the phone.

local LOG = "[CageNights] "
local found, lib = pcall(require, "phone_comms")
if not found or type(lib) ~= "table" then
    vise.log(LOG .. "this VISE has no contacts for the phone, Crane's messages are only shown")
    return
end
local Phone: any = lib

local crane: any = nil
local seen = 0
local told = false
local no_calls = "No calls. Look for the fists on your map."

local face: string? = nil
local tries = 0

local function enlist(subtitle: string): any
    return Phone.contact({
        id = "cage_nights_crane",
        name = "Crane",
        subtitle = subtitle,
        avatar = face,
        callable = true,
        textable = true,
        -- He does not talk on the phone, he writes.
        on_call = function(c: any)
            pcall(function() c:hangup() end)
            c:send_text(no_calls, { delay_ms = 1500 })
        end,
    })
end

local function contact(subtitle: string): any
    if crane == nil then
        crane = enlist(subtitle)
    end
    return crane
end

-- His picture, asked for until it is there or the tries are up. Without it the phone shows somebody of its own.
local function picture(subtitle: string)
    local gui = (vise :: any).gameui
    if face ~= nil or tries >= 20 or type(gui) ~= "table" or type(gui.picture_load) ~= "function" then
        return
    end
    tries += 1
    local ok, key, why = pcall(gui.picture_load, "cage_nights_images/crane.png", "cage_nights_crane")
    if ok and type(key) == "string" then
        face = key
        vise.log(LOG .. "Crane's picture is there: " .. key)
        if crane ~= nil then
            crane = enlist(subtitle) or crane
        end
    elseif tries == 20 then
        vise.log(LOG .. "no picture of Crane: " .. tostring(if ok then why else key))
    end
end

-- { subtitle, no_calls, items = { { n, text, shown } } }: everything he wrote lately, the oldest first, again and again.
pcall(vise.events.on, "cage_nights:letters", function(d: any)
    if type(d) ~= "table" or type(d.items) ~= "table" then
        return
    end
    if type(d.no_calls) == "string" and d.no_calls ~= "" then
        no_calls = d.no_calls
    end
    local subtitle = if type(d.subtitle) == "string" then d.subtitle else ""
    picture(subtitle)
    local c = contact(subtitle)
    if c == nil then
        return
    end
    local new, old = 0, true
    for _, item in d.items do
        if type(item) == "table" and type(item.n) == "number" and type(item.text) == "string" and item.n > seen then
            seen = item.n
            new += 1
            old = old and item.old == true
            -- The mod has shown it already, with the sound of the phone.
            c:send_text(item.text, { silent = true })
        end
    end
    if new > 0 and old then
        c:mark_read()
    end
    if new > 0 or not told then
        told = true
        vise.log(string.format("%sCrane is in the phone, contact %s, %d new, last number %d", LOG, tostring(c.native_id), new, seen))
    end
end)
