import QtQuick 2.0
import QtTest 1.0
import "../../qml/components"

TestCase {
    name: "legend"

    Component {
        id: component
        Legend { }
    }

    function test_the_scale_goes_from_the_normal_to_the_accent_color() {
        var legend = component.createObject(null, { buckets: 5 })
        compare(legend.step(0), legend.worst)
        compare(legend.step(4), legend.best)
        verify(legend.best !== legend.worst)
        legend.buckets = 1
        compare(legend.step(0), legend.best)
        legend.destroy()
    }
}
