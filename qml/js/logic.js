// pure functions shared by the QML files, covered by tests/qml
.pragma library

// a color as the text a canvas takes. canvases are only given colors as text: with Qt 5.6 a
// color value is drawn but not remembered as the current one
function cssColor(color, opacity) {
    var alpha = opacity === undefined ? color.a : color.a * opacity
    return "rgba(" + Math.round(color.r * 255) + ", " + Math.round(color.g * 255) + ", "
            + Math.round(color.b * 255) + ", " + alpha + ")"
}

// canvas color of a place on the quality scale, which goes from the color `worst` to the color
// `best`. `neutral` is given back when there is no quality
function qualityCss(bucket, count, opacity, neutral, worst, best) {
    if (bucket < 0)
        return neutral
    var ratio = count > 1 ? bucket / (count - 1) : 1
    function mix(from, to) {
        return Math.round((from + (to - from) * ratio) * 255)
    }
    return "rgba(" + mix(worst.r, best.r) + ", " + mix(worst.g, best.g) + ", " + mix(worst.b, best.b) + ", " + opacity + ")"
}

// the number kept with the first of the `boxes` {x, y, width, height, track} holding a point,
// or within `reach` of it. -1 when there is none
function trackAt(boxes, x, y, reach) {
    for (var i = 0; i < boxes.length; i++) {
        var box = boxes[i]
        if (x >= box.x - reach && x <= box.x + box.width + reach && y >= box.y - reach && y <= box.y + box.height + reach)
            return box.track
    }
    return -1
}

// canvas angle (radians, 0 on the right) of an angle in turns (0 at the top), both clockwise
function canvasAngle(turn) {
    return turn * 2 * Math.PI - Math.PI / 2
}

function pad(number) {
    return number < 10 ? "0" + number : "" + number
}

// time of the day of a date in milliseconds
function clock(milliseconds, seconds) {
    var date = new Date(milliseconds)
    var text = pad(date.getHours()) + ":" + pad(date.getMinutes())
    return seconds ? text + ":" + pad(date.getSeconds()) : text
}

// whether two boxes {x, y, width, height} cover a common place
function overlap(a, b) {
    return a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

// where to put `box` so that it covers none of the `placed` ones: as close as possible to where
// it is, moved along x (or y when `vertical`) by multiples of `step`, between `min` and `max`.
// given back where it was when there is no room
function avoid(placed, box, vertical, step, min, max) {
    for (var attempt = 0; attempt < 40; attempt++) {
        var shift = Math.ceil(attempt / 2) * step * (attempt % 2 ? 1 : -1)
        var moved = { x: box.x + (vertical ? 0 : shift), y: box.y + (vertical ? shift : 0),
                      width: box.width, height: box.height }
        var from = vertical ? moved.y : moved.x
        if (from < min || from + (vertical ? box.height : box.width) > max)
            continue
        var free = true
        for (var i = 0; i < placed.length && free; i++)
            free = !overlap(placed[i], moved)
        if (free)
            return moved
    }
    return box
}

// the same as `avoid`, with `rows` rows: the box is also tried moved across by multiples of
// `rowStep`. a further row is preferred to a longer move along, so that the box stays near its place
function place(placed, box, vertical, step, min, max, rowStep, rows) {
    for (var attempt = 0; attempt < 40; attempt++) {
        var shift = Math.ceil(attempt / 2) * step * (attempt % 2 ? 1 : -1)
        for (var row = 0; row < rows; row++) {
            var moved = { x: box.x + (vertical ? row * rowStep : shift), y: box.y + (vertical ? shift : row * rowStep),
                          width: box.width, height: box.height }
            var from = vertical ? moved.y : moved.x
            if (from < min || from + (vertical ? box.height : box.width) > max)
                continue
            var free = true
            for (var i = 0; i < placed.length && free; i++)
                free = !overlap(placed[i], moved)
            if (free)
                return moved
        }
    }
    return box
}

// [hue, saturation, lightness] of a color, between 0 and 1. Qt 5.6 colors have no hue property
function hsl(color) {
    var high = Math.max(color.r, color.g, color.b), low = Math.min(color.r, color.g, color.b)
    var lightness = (high + low) / 2, range = high - low
    if (range === 0)
        return [0, 0, lightness]
    var saturation = range / (1 - Math.abs(2 * lightness - 1))
    var hue
    if (high === color.r)
        hue = ((color.g - color.b) / range + 6) % 6
    else if (high === color.g)
        hue = (color.b - color.r) / range + 2
    else
        hue = (color.r - color.g) / range + 4
    return [hue / 6, Math.min(1, saturation), lightness]
}

// the color {r, g, b} of a hue, saturation and lightness between 0 and 1
function rgb(hue, saturation, lightness) {
    var sixth = ((hue % 1) + 1) % 1 * 6
    var chroma = (1 - Math.abs(2 * lightness - 1)) * saturation
    var other = chroma * (1 - Math.abs(sixth % 2 - 1))
    var parts = sixth < 1 ? [chroma, other, 0] : sixth < 2 ? [other, chroma, 0] : sixth < 3 ? [0, chroma, other]
              : sixth < 4 ? [0, other, chroma] : sixth < 5 ? [other, 0, chroma] : [chroma, 0, other]
    var base = lightness - chroma / 2
    return { r: parts[0] + base, g: parts[1] + base, b: parts[2] + base, a: 1 }
}

// the color of what is selected: vivid, and opposite in hue to the accent color of the theme,
// which the charts already use for the quality. the theme has no color of its own for this
function selectionColor(accent) {
    return rgb(hsl(accent)[0] + 0.5, 1, 0.6)
}

// the color at `ratio` (0 to 1) of the way from a color to another: {r, g, b}
function mix(from, to, ratio) {
    return { r: from.r + (to.r - from.r) * ratio, g: from.g + (to.g - from.g) * ratio,
             b: from.b + (to.b - from.b) * ratio, a: 1 }
}
