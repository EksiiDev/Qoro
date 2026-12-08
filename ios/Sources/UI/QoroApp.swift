import SwiftUI

@main
struct QoroApp: App {
    @StateObject private var vm = QoroViewModel()
    @Environment(\.scenePhase) private var scenePhase
    @State private var showSettings = false

    var body: some Scene {
        WindowGroup {
            ZStack {
                QoroColors.canvas.ignoresSafeArea()

                if showSettings {
                    AudioSettingsView(vm: vm, onBack: { showSettings = false })
                } else if vm.connectionState == .connected || vm.connectionState == .reconnecting {
                    RoomView(vm: vm, onOpenSettings: { showSettings = true })
                } else {
                    ConnectView(vm: vm, onOpenSettings: { showSettings = true })
                }
            }
            .tint(QoroColors.accentLavender)
            .preferredColorScheme(.dark)
            .onOpenURL { url in
                vm.applyInviteUri(url)
            }
        }
        .onChange(of: scenePhase) { phase in
            switch phase {
            case .active:
                vm.setUiVisible(true)
                vm.refreshHardware()
            case .background, .inactive:
                vm.setUiVisible(false)
            @unknown default:
                break
            }
        }
    }
}
