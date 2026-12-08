import SwiftUI
import UIKit

/// Qoro v2 — Warm Dusk Pastel design tokens (Catppuccin Mocha × Impeccable iOS HIG).
/// Zero neon saturation, zero continuous blur/glow GPU load, WCAG AA/AAA contrast.
enum QoroColors {
    static let canvas = Color(hex: 0x11111B)          // Mocha Crust
    static let surfaceGroup = Color(hex: 0x181825)    // Mocha Mantle
    static let surfaceControl = Color(hex: 0x1E1E2E)  // Mocha Base
    static let surfaceActive = Color(hex: 0x2A2B3D)   // Mocha Surface0
    static let divider = Color(hex: 0x27283A)         // Hairline separator

    static let textPrimary = Color(hex: 0xCDD6F4)     // Mocha Text
    static let textSecondary = Color(hex: 0xA6ADC8)   // Mocha Subtext0
    static let textMuted = Color(hex: 0x8B91AA)       // Mocha Overlay1+

    static let accentLavender = Color(hex: 0xB4BEFE)
    static let accentLavenderSoft = Color(hex: 0x24263B)

    static let voiceSage = Color(hex: 0xA6E3A1)
    static let voiceSageSoft = Color(hex: 0x1D2B27)

    static let routeTeal = Color(hex: 0x94E2D5)

    static let warnPeach = Color(hex: 0xFAB387)
    static let warnPeachSoft = Color(hex: 0x2B2220)

    static let dangerRose = Color(hex: 0xF38BA8)
    static let dangerRoseSoft = Color(hex: 0x2B1E27)

    static let avatarPalette: [(bg: Color, ink: Color)] = [
        (Color(hex: 0x28273E), Color(hex: 0xB4BEFE)),
        (Color(hex: 0x1E2D2B), Color(hex: 0x94E2D5)),
        (Color(hex: 0x30242E), Color(hex: 0xF5C2E7)),
        (Color(hex: 0x302721), Color(hex: 0xFAB387)),
        (Color(hex: 0x202939), Color(hex: 0x89B4FA)),
    ]

    static func avatarColors(seed: Int) -> (bg: Color, ink: Color) {
        let count = avatarPalette.count
        let idx = ((seed % count) + count) % count
        return avatarPalette[idx]
    }
}

extension Color {
    init(hex: UInt32, alpha: Double = 1.0) {
        let r = Double((hex >> 16) & 0xFF) / 255.0
        let g = Double((hex >> 8) & 0xFF) / 255.0
        let b = Double(hex & 0xFF) / 255.0
        self.init(.sRGB, red: r, green: g, blue: b, opacity: alpha)
    }
}

enum QoroHaptics {
    static func trigger(_ style: UIImpactFeedbackGenerator.FeedbackStyle) {
        let gen = UIImpactFeedbackGenerator(style: style)
        gen.prepare()
        gen.impactOccurred()
    }
}

/// Clean tonal grouped inset container (zero borders, zero card-in-card nesting).
struct QoroGroup<Content: View>: View {
    var background: Color = QoroColors.surfaceGroup
    @ViewBuilder let content: () -> Content

    var body: some View {
        VStack(spacing: 0) {
            content()
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(background)
        .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
    }
}

struct QoroDivider: View {
    var indent: CGFloat = 16

    var body: some View {
        Rectangle()
            .fill(QoroColors.divider)
            .frame(height: 0.5)
            .padding(.leading, indent)
    }
}

struct QoroSectionHeader: View {
    let title: String

    var body: some View {
        Text(title)
            .font(.footnote.weight(.medium))
            .foregroundColor(QoroColors.textSecondary)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.leading, 4)
            .padding(.top, 6)
    }
}

struct QoroFieldRow: View {
    let label: String
    @Binding var text: String
    let placeholder: String
    var isSecret: Bool = false
    var keyboard: UIKeyboardType = .default

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(label)
                .font(.caption.weight(.medium))
                .foregroundColor(QoroColors.textSecondary)

            if isSecret {
                SecureField("", text: $text, prompt: Text(placeholder).foregroundColor(QoroColors.textMuted))
                    .font(.subheadline.weight(.medium))
                    .foregroundColor(QoroColors.textPrimary)
                    .keyboardType(keyboard)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
            } else {
                TextField("", text: $text, prompt: Text(placeholder).foregroundColor(QoroColors.textMuted))
                    .font(.subheadline.weight(.medium))
                    .foregroundColor(QoroColors.textPrimary)
                    .keyboardType(keyboard)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
            }
        }
        .frame(maxWidth: .infinity, minHeight: 58, alignment: .leading)
        .padding(.horizontal, 16)
        .padding(.vertical, 10)
    }
}

struct QoroAvatar: View {
    let name: String
    let seed: Int
    let speaking: Bool
    let muted: Bool

    var body: some View {
        let colors = muted
            ? (bg: QoroColors.surfaceControl, ink: QoroColors.textMuted)
            : QoroColors.avatarColors(seed: seed)
        let initial = String(name.trimmingCharacters(in: .whitespaces).prefix(1)).uppercased()

        ZStack {
            if speaking && !muted {
                Circle()
                    .stroke(QoroColors.voiceSage, lineWidth: 2)
                    .frame(width: 44, height: 44)
            }
            Circle()
                .fill(colors.bg)
                .frame(width: 38, height: 38)
                .overlay(
                    Text(initial.isEmpty ? "?" : initial)
                        .font(.subheadline.weight(.semibold))
                        .foregroundColor(colors.ink)
                )
        }
        .frame(width: 44, height: 44)
    }
}

/// Minimal 3-bar acoustic glyph replacing loud oval "KONUŞUYOR" pill badges.
struct SpeakingWaveGlyph: View {
    let active: Bool
    var color: Color = QoroColors.voiceSage

    var body: some View {
        let tint = active ? color : QoroColors.textMuted.opacity(0.35)
        HStack(spacing: 2.5) {
            RoundedRectangle(cornerRadius: 1.5)
                .fill(tint)
                .frame(width: 2.5, height: active ? 7 : 3)
            RoundedRectangle(cornerRadius: 1.5)
                .fill(tint)
                .frame(width: 2.5, height: active ? 13 : 3)
            RoundedRectangle(cornerRadius: 1.5)
                .fill(tint)
                .frame(width: 2.5, height: active ? 9 : 3)
        }
        .frame(height: 14)
    }
}

struct QoroNotice: View {
    let message: String
    var isError: Bool = false

    var body: some View {
        let bg = isError ? QoroColors.dangerRoseSoft : QoroColors.warnPeachSoft
        let fg = isError ? QoroColors.dangerRose : QoroColors.warnPeach

        HStack(alignment: .center, spacing: 10) {
            Image(systemName: isError ? "exclamationmark.shield" : "info.circle")
                .font(.subheadline)
                .foregroundColor(fg)
            Text(message)
                .font(.footnote)
                .foregroundColor(fg)
                .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 11)
        .background(bg)
        .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
    }
}

/// Bespoke Qoro Squircle-Aperture Q brand mark (Warm Lavender open ring + Voice Sage acoustic tail).
struct QoroLogoMark: View {
    var size: CGFloat = 26

    var body: some View {
        Canvas { context, canvasSize in
            let s = min(canvasSize.width, canvasSize.height) / 64.0
            let strokeStyle = StrokeStyle(lineWidth: 8.5 * s, lineCap: .round, lineJoin: .round)

            var ring = Path()
            ring.move(to: CGPoint(x: 34.5 * s, y: 50.5 * s))
            ring.addLine(to: CGPoint(x: 24.5 * s, y: 50.5 * s))
            ring.addCurve(
                to: CGPoint(x: 10.0 * s, y: 36.0 * s),
                control1: CGPoint(x: 16.5 * s, y: 50.5 * s),
                control2: CGPoint(x: 10.0 * s, y: 44.0 * s)
            )
            ring.addLine(to: CGPoint(x: 10.0 * s, y: 24.5 * s))
            ring.addCurve(
                to: CGPoint(x: 24.5 * s, y: 10.0 * s),
                control1: CGPoint(x: 10.0 * s, y: 16.5 * s),
                control2: CGPoint(x: 16.5 * s, y: 10.0 * s)
            )
            ring.addLine(to: CGPoint(x: 36.0 * s, y: 10.0 * s))
            ring.addCurve(
                to: CGPoint(x: 50.5 * s, y: 24.5 * s),
                control1: CGPoint(x: 44.0 * s, y: 10.0 * s),
                control2: CGPoint(x: 50.5 * s, y: 16.5 * s)
            )
            ring.addLine(to: CGPoint(x: 50.5 * s, y: 34.5 * s))

            context.stroke(ring, with: .color(QoroColors.accentLavender), style: strokeStyle)

            var tail = Path()
            tail.move(to: CGPoint(x: 38.5 * s, y: 38.5 * s))
            tail.addLine(to: CGPoint(x: 52.0 * s, y: 52.0 * s))
            context.stroke(tail, with: .color(QoroColors.voiceSage), style: strokeStyle)
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }
}
