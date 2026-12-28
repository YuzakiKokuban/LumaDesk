using Microsoft.UI.Reactor;
using Microsoft.UI.Reactor.Core;
using Microsoft.UI.Xaml.Controls;
using JiYaoChu.Interop;
using JiYaoChu.Model;
using JiYaoChu.Services;
using JiYaoChu.Ui;
using static Microsoft.UI.Reactor.Factories;

namespace JiYaoChu.Pages;

public sealed class GpuSettingsSection : SettingsPage
{
    public override Element Render()
    {
        var (busy, setBusy) = UseState(false);
        var (failure, setFailure) = UseState<string?>(null);
        var (draft, setDraft) = UseState(PageContext.GpuDraft);
        var (confirmRestart, setConfirmRestart) = UseState(false);
        var machine = UseExternalStore(MachineStore.Subscribe, () => MachineStore.Snapshot).ForPage("display");
        var (reader, resource) = UseSettings(() => Backend.CallAsync<GpuModeInfo>("get_gpu_mode_info"));
        var info = resource.Match<GpuModeInfo?>(() => null, value => value, _ => null);
        var current = info?.ConfiguredMode;
        var validDraft = info is null ? draft : PageContext.ReconcileGpu(draft, info);
        var target = validDraft ?? current;
        void UpdateDraft(GpuMode? value) { PageContext.GpuDraft = value; setDraft(value); }
        UseEffect(() => { if (draft != validDraft) UpdateDraft(validDraft); }, draft, validDraft);
        var pending = info?.PendingReboot == true;

        void Settled(string? error, string? success)
        {
            setFailure(error);
            if (success is not null) { PageContext.ClearGpuDraft(target); setDraft(PageContext.GpuDraft); }
            reader.Refresh();
            MachineStore.Refresh();
        }

        var sections = new List<Element>();
        sections.Add(Chrome.Feedback(failure ?? resource.Error, null));
        if (pending)
        {
            sections.Add(Chrome.SectionCard("模式已保存，重启后生效",
                Body("请先保存正在编辑的文件。固件配置已更新，当前显示路由可能尚未改变。").TextWrapping(Microsoft.UI.Xaml.TextWrapping.Wrap),
                confirmRestart
                    ? HStack(10,
                        Button("确认重启（30 秒后）", Act.Fire("restart_system", () => Backend.CallAsync("restart_system"),
                            (error, _) => setFailure(error), setBusy)).AccentButton().IsEnabled(!busy),
                        Button("取消", () => setConfirmRestart(false)).SubtleButton())
                    : Button("准备重启", () => setConfirmRestart(true)).AccentButton().IsEnabled(!busy)));
        }

        sections.Add(resource.Match<Element>(
            () => Chrome.SectionCard("显卡输出模式", HStack(12, ProgressRing().IsActive(true), Body("正在读取固件配置…"))),
            value =>
            {
                var firmware = Chrome.Field("固件配置", GpuModes.Label(value.ConfiguredMode));
                var reload = Button("重新读取", reader.Refresh).SubtleButton().IsEnabled(!busy);
                if (!value.Supported)
                    return Chrome.SectionCard("显卡输出模式", firmware,
                        Body(value.Reason.Length > 0 ? value.Reason : "此机型暂不支持切换显卡输出模式。")
                            .Foreground(Theme.SecondaryText).TextWrapping(Microsoft.UI.Xaml.TextWrapping.Wrap),
                        reload);

                var save = Button(busy ? "正在保存…" : "保存模式", Act.Fire("set_gpu_mode", async () =>
                {
                    if (target is { } mode) await Backend.CallAsync("set_gpu_mode", new { mode = GpuModes.Wire(mode) });
                }, Settled, setBusy)).AutomationName("保存显卡模式").AccentButton()
                    .IsEnabled(!busy && target is not null && target != current);
                return Chrome.SectionCard("显卡输出模式", firmware,
                    Body("保存后，固件将在下次重启时应用所选模式。")
                        .Foreground(Theme.SecondaryText).TextWrapping(Microsoft.UI.Xaml.TextWrapping.Wrap),
                    !value.RebootStatusKnown ? Caption("暂时无法确认系统启动时间，待重启状态可能需要重新检查。")
                        .Foreground(Theme.SecondaryText).TextWrapping(Microsoft.UI.Xaml.TextWrapping.Wrap) : Grid([], []),
                    VStack(10, [.. GpuModes.All.Select(mode => Chrome.ModeOption(
                        "gpu-output", GpuModes.Name(mode), GpuModes.Description(mode),
                        selected: mode == target,
                        enabled: !busy && (mode != GpuMode.Igpu || value.SupportsIgpu),
                        onSelect: () => { UpdateDraft(mode == current ? null : mode); setFailure(null); }))]),
                    !value.SupportsIgpu
                        ? Caption(value.Reason.Length > 0 ? value.Reason : "此机型的核显模式尚未完成适配。")
                            .Foreground(Theme.SecondaryText).TextWrapping(Microsoft.UI.Xaml.TextWrapping.Wrap)
                        : Grid([], []),
                    HStack(12, save, reload));
            },
            error => Chrome.SectionCard("显卡输出模式", Chrome.Notice("暂时无法读取", error.Message, InfoBarSeverity.Warning),
                Button("重新读取", reader.Refresh).SubtleButton())));

        var gpu = machine.Status?.Gpu;
        sections.Add(Chrome.SectionCard("图形处理器",
            Chrome.Field("型号", gpu?.Name is { Length: > 0 } name ? name : "未检测到"),
            Chrome.Field("显存容量", gpu?.VramTotalMb is { } mb ? $"{Math.Round(mb / 1024.0, 1)} GB" : "未提供"),
            Chrome.Field("温度", gpu?.Temp is { } temp ? $"{temp:0.#} °C" : "暂未取得"),
            Caption("独立显卡会在混合模式下按需休眠，部分遥测读数可能暂时不可用。").Foreground(Theme.SecondaryText)));
        return VStack(14, [.. sections]);
    }
}
