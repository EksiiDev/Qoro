import SwiftUI

/// Minimalist horizontal voice level bar (zero GPU glow/blur).
struct VadMeterBar: View {
    let rmsDb: Float
    let thresholdDb: Float
    let speaking: Bool
    let muted: Bool
    var showReadout: Bool = false
    var barHeight: CGFloat = 4

    private var safeRms: Float { rmsDb.isFinite ? rmsDb : -96.0 }
    private var safeThreshold: Float { thresholdDb.isFinite ? thresholdDb : -42.0 }

    private var normLevel: CGFloat {
        CGFloat(min(max((safeRms + 72.0) / 72.0, 0.0), 1.0))
    }

    private var normThreshold: CGFloat {
        CGFloat(min(max((safeThreshold + 72.0) / 72.0, 0.04), 0.96))
    }

    private var fillColor: Color {
        if muted { return QoroColors.dangerRose.opacity(0.35) }
        if speaking { return QoroColors.voiceSage }
        return QoroColors.accentLavender.opacity(0.50)
    }

    var body: some View {
        VStack(spacing: 6) {
            if showReadout {
                HStack {
                    Text(muted ? "Mikrofon kapalı" : "\(Int(safeRms)) dB")
                        .font(.caption.monospacedDigit())
                        .foregroundColor(speaking && !muted ? QoroColors.voiceSage : QoroColors.textSecondary)
                    Spacer()
                    Text("Eşik \(Int(safeThreshold)) dB")
                        .font(.caption.monospacedDigit())
                        .foregroundColor(QoroColors.textMuted)
                }
            }

            GeometryReader { geo in
                ZStack(alignment: .leading) {
                    Capsule()
                        .fill(QoroColors.surfaceControl)

                    Capsule()
                        .fill(fillColor)
                        .frame(width: max(0, geo.size.width * normLevel))

                    Rectangle()
                        .fill(QoroColors.textSecondary.opacity(0.75))
                        .frame(width: 2, height: barHeight)
                        .offset(x: geo.size.width * normThreshold)
                }
            }
            .frame(height: barHeight)
        }
    }
}
