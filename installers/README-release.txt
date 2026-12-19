凡人问仙录·大荒行（DaHuangXing-RS）v0.2.0
==========================================

M1 首个可玩垂直切片 · Windows x86_64 / Linux x86_64

【游戏简介】
2D 俯视角实时动作 RPG + 沙盒修仙模拟（单机离线）。
M1 闭环：创建人物 → 石灯渡悬赏板接榜 → 过桥进入黑风林 → 实时战斗、拾取并穿戴装备
→ 击败首领「黑风狼王」获 30 功德 → 返回悬赏板领奖 → 三槽存档 → 关闭重开后读档恢复。

【运行要求】
- Windows 10/11 x86_64，支持 OpenGL 3.3 的显卡与驱动。
- Linux x86_64（需 X11/Wayland 桌面环境与 OpenGL 3.3；本版 Linux 包已在 WSL Ubuntu 24.04 以无头自检验证，
  未在 Linux 桌面实机验证画面）。
- 游戏目录结构：可执行文件 + 桥接库（dhx_godot.dll / libdhx_godot.so）+ data/（内容定义，必须与可执行文件同级）。

【操作键位】
W A S D      移动（按住）
鼠标         瞄准
鼠标左键     普攻（扇形近战）
鼠标右键     格挡（按住；减伤 50%，移速 60%，格挡中不能施法）
Q            青元剑气（木·直线弹道）
E            赤炎火球（火·范围爆炸 + 灼烧）
R            灵盾术（护盾）
F / Space    遁术（朝瞄准方向位移）
G            交互（悬赏板 / NPC 对话 / 传送点）
Z            打坐开关（回气血与灵力）
I            行囊与装备面板
M            悬赏面板
K            存读档面板
C            修炼面板（打坐 / 闭关 / 冲关）
Esc          关闭面板 / 暂停菜单（暂停冻结模拟）

【快速上手】
1. 主菜单点「新游戏」→ 填写姓名、选出身与灵根、分配属性 → 「踏入大荒」。
2. 在石灯渡向上走到村中悬赏板，按 G 打开悬赏面板 → 点「接取悬赏」→ Esc 关闭。
3. 向右走过石桥到传送点，按 G 进入黑风林。
4. 沿林间小路向东推进；首领半血后会震地（红圈预警）与冲锋（预警线），注意走位。
5. 拾取掉落的装备：按 I 打开行囊 → 点「装备」；安全处可按 Z 打坐回血回灵。
6. 击败黑风狼王（+30 功德、任务完成）→ 原路返回石灯渡悬赏板按 G →「领取奖赏」。
7. 按 K 打开存读档面板 → 选槽位「保存」；Esc 暂停 →「返回主菜单」→「读取存档」恢复。
8. 按 C 打开修炼面板：点「闭关 90 日」积攒修为（小境界自动精进），炼气九层圆满后点「冲关！」突破筑基。

【存档位置】
- Windows：%APPDATA%\Godot\app_userdata\凡人问仙录·大荒行\saves
- Linux：~/.local/share/godot/app_userdata/凡人问仙录·大荒行/saves
三槽存档，每槽保留最近两代；最新一代损坏时自动回退上一代。

【命令行自检】
DaHuangXing-RS.exe --headless -- --selftest        （Windows）
./DaHuangXing-RS.x86_64 --headless -- --selftest   （Linux）
输出 DHX_SELFTEST_OK 表示内容加载、建局、存档、读档往返正常。

【已知限制】
- 仅 Windows x86_64 与 Linux x86_64 提供发行包；Web（Wasm）因 gdext 不支持而暂不提供；macOS 未构建。
- M1 范围：不含修炼/突破、宗门、NPC 自主生态、交易/生产/洞府、天劫/飞升、音效音乐、设置界面。
- 存档仅 schema 1，无迁移；内容定义变更后旧档会被拒绝。
- 美术为像素风原型占位素材（怪物序列帧 Pixel Adventure，CC0 1.0）；界面以程序化绘制为主。

【许可与素材】
详见 THIRD_PARTY_NOTICES.txt。Godot Engine 4.7.2（MIT）、godot-rust 0.5.6（MPL-2.0）、
Pixel Adventure 1/2（Pixel Frog，CC0 1.0）。不含 Pixel_Poem 的 Dungeon Asset Pack（禁止再分发）。

【项目地址】
https://github.com/jinbilianshao99/DaHuangXing-RS