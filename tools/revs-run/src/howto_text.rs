//! How to Play: every topic, page and text, in the game's five languages
//! (approved 2026-12-23; English is final, the others are drafts for a reader
//! of each: French, Spanish, Chinese). A line ends where the text has `\n`;
//! the rest is wrapped to the page (howto.rs). `{Name}`: a key or button of
//! the control scheme in use (howto.rs `key`).

use super::{Page, Pic, Topic};

/// (The first topic's two pages are the lists of keys: howto.rs `rows`.)
pub const TOPICS: [Topic; 13] = [
    // 1
    Topic {
        title: [
            "Basic Controls",
            "Commandes de base",
            "Controles básicos",
            "基本操作",
            "基本操作",
        ],
        pages: &[
        ],
    },
    // 2
    Topic {
        title: [
            "Aiming & Shooting",
            "Viser et tirer",
            "Apuntar y disparar",
            "瞄准攻击",
            "瞄準攻擊",
        ],
        pages: &[
            // 2.1
            Page {
                title: [
                    "Aiming & Shooting",
                    "Viser et tirer",
                    "Apuntar y disparar",
                    "瞄准攻击",
                    "瞄準攻擊",
                ],
                text: [
                    "{Aim} raises your weapon. Press it again to lower it.\nAim with {AimMove}, shoot with {Fire}.\n{Reload} reloads, if you have ammo left in reserve.",
                    "{Aim} lève votre arme. Appuyez encore pour la baisser.\nVisez avec {AimMove}, tirez avec {Fire}.\n{Reload} recharge, si vous avez des munitions en réserve.",
                    "{Aim} levanta el arma. Púlsalo otra vez para bajarla.\nApunta con {AimMove}, dispara con {Fire}.\n{Reload} recarga, si tienes reservas de munición.",
                    "{Aim} 拿起武器，再按一次放下。\n用 {AimMove} 瞄准，用 {Fire} 攻击。\n只要有备用弹药，按 {Reload} 即可装弹。",
                    "{Aim} 拿起武器，再按一次放下。\n用 {AimMove} 瞄準，用 {Fire} 攻擊。\n只要有備用彈藥，按 {Reload} 即可裝彈。",
                ],
                pic: Pic::Part(1, 0, 132.0),
            },
            // 2.2
            Page {
                title: [
                    "Knife & Quick Moves",
                    "Couteau et esquive",
                    "Cuchillo y esquiva",
                    "匕首与躲避",
                    "匕首與躲避",
                ],
                text: [
                    "{Knife} readies the knife. Press it again to swing. It's a good way to save ammo.\nWhile aiming, {Dodge} dodges axes, arrows and other projectiles.\n{Turn} turns you around quickly.",
                    "{Knife} équipe le couteau. Appuyez encore pour attaquer et économiser des munitions.\nEn visant, {Dodge} esquive les haches, les flèches et autres projectiles.\n{Turn}\u{a0}: demi-tour rapide.",
                    "{Knife} prepara el cuchillo. Púlsalo otra vez para usarlo y ahorrar munición.\nApuntando, {Dodge} esquiva hachas, flechas y otros proyectiles.\n{Turn}: giro rápido.",
                    "{Knife} 拿起匕首，再按一次进行斩击。\n匕首没有数量限制。\n瞄准时按 {Dodge} 可躲避飞来的斧头和箭。\n{Turn} 快速转身。",
                    "{Knife} 拿起匕首，再按一次進行斬擊。\n匕首沒有數量限制。\n瞄準時按 {Dodge} 可躲避飛來的斧頭和箭。\n{Turn} 快速轉身。",
                ],
                pic: Pic::Part(2, 0, 128.0),
            },
            // 2.3
            Page {
                title: [
                    "Aim Options",
                    "Options de visée",
                    "Opciones de apuntado",
                    "瞄准设定",
                    "瞄準設定",
                ],
                text: [
                    "Options, Game Settings, Controls sets your aim speed and can invert up and down.\nWith Auto-aim on, your aim can lock on to a target, but not while you aim with the mouse.",
                    "Options, Paramètres, Commandes\u{a0}: réglez la vitesse de visée ou inversez le haut et le bas. Avec la visée automatique, la visée peut se fixer sur une cible, mais pas quand vous visez à la souris.",
                    "Opciones, Ajustes del juego, Controles: cambia la velocidad al apuntar o invierte arriba y abajo. Con el apuntado automático la mira puede fijarse en un objetivo, pero no si apuntas con el ratón.",
                    "在选项→游戏设定→操作设定中可变更瞄准速度和上下反转。\n使用自动瞄准时，可自动锁定目标，但用 {Mouse} 瞄准时不会锁定。",
                    "在選項→遊戲設定→操作設定中可變更瞄準速度和上下反轉。\n使用自動瞄準時，可自動鎖定目標，但用 {Mouse} 瞄準時不會鎖定。",
                ],
                pic: Pic::Cell(4, 6),
            },
        ],
    },
    // 3
    Topic {
        title: [
            "Changing Weapons",
            "Changer d'arme",
            "Cambiando de armas",
            "更换武器",
            "更換武器",
        ],
        pages: &[
            // 3.1
            Page {
                title: [
                    "Changing Weapons",
                    "Changer d'arme",
                    "Cambiar armas",
                    "更换武器",
                    "更換武器",
                ],
                text: [
                    "If you have at least two guns, you can change between them anytime with {Swap}.",
                    "Si vous avez plusieurs armes, vous pouvez changer d'arme à tout moment avec {Swap}.",
                    "Si tienes más de un arma, podrás cambiar de arma en todo momento con {Swap}.",
                    "如果持有2种以上武器，可随时用 {Swap} 进行武器替换。",
                    "如果持有2種以上武器，可隨時用 {Swap} 進行武器替換。",
                ],
                pic: Pic::Cell(0, 5),
            },
            // 3.2
            Page {
                title: [
                    "Quick Inventory",
                    "Inventaire rapide",
                    "Inventario rápido",
                    "快速道具库",
                    "快速道具庫",
                ],
                text: [
                    "Hold {Quick} to see what you carry.\nChoose with {QMove} and let go: weapons and grenades are equipped, ammo reloads, healing items are used at once.\nThe match goes on.",
                    "Maintenez {Quick} pour voir vos objets.\nChoisissez avec {QMove} et relâchez\u{a0}: armes et grenades sont équipées, les munitions rechargent, les soins sont utilisés aussitôt.\nLe match continue.",
                    "Mantén {Quick} para ver lo que llevas.\nElige con {QMove} y suelta: las armas y granadas se equipan, la munición recarga y las curas se usan al momento.\nLa partida sigue.",
                    "按住 {Quick} 显示道具。\n用 {QMove} 选择，放开即可：武器和手榴弹会装备，弹药会装弹，恢复道具会立即使用。\n对战仍在进行。",
                    "按住 {Quick} 顯示道具。\n用 {QMove} 選擇，放開即可：武器和手榴彈會裝備，彈藥會裝彈，恢復道具會立即使用。\n對戰仍在進行。",
                ],
                pic: Pic::Quick,
            },
        ],
    },
    // 4
    Topic {
        title: [
            "Button Actions",
            "Actions",
            "Acciones según contexto",
            "快捷键行动",
            "快捷鈕行動",
        ],
        pages: &[
            // 4.1
            Page {
                title: [
                    "Action Button",
                    "Bouton d'action",
                    "Botón de acción",
                    "动作按键",
                    "動作按鍵",
                ],
                text: [
                    "When an action icon appears, press {Interact} to pick up items, open item boxes and more.\nAmmo and grenades fill the stacks you carry before they take a new slot.",
                    "Lorsque l'icône action s'affiche, {Interact} ramasse un objet, ouvre une boîte, etc.\nMunitions et grenades complètent d'abord celles que vous avez, avant de prendre un nouvel emplacement.",
                    "Cuando aparezca el icono de acción, pulsa {Interact} para recoger ítems, abrir cajas y más. La munición y las granadas se suman primero a las que ya llevas, antes de ocupar otra ranura.",
                    "显示动作图标时，按 {Interact}可捡拾道具、打开道具箱等。\n弹药和手榴弹会先加到已持有的同种道具中，之后才占用新的空间。",
                    "顯示動作圖示時，按 {Interact}可撿拾道具、打開道具箱等。\n彈藥和手榴彈會先加到已持有的同種道具中，之後才佔用新的空間。",
                ],
                pic: Pic::Cell(4, 1),
            },
            // 4.2
            Page {
                title: [
                    "Doors & Ladders",
                    "Portes et échelles",
                    "Puertas y escaleras",
                    "大门和梯子",
                    "大門和梯子",
                ],
                text: [
                    "{Interact} opens unlocked doors. Press it twice to throw a door open.\nIt also climbs ladders, raises one that lies on the ground, and jumps down from roofs and upper floors.",
                    "{Interact} ouvre les portes. Appuyez deux fois pour enfoncer la porte.\nIl sert aussi à monter aux échelles, à relever une échelle tombée par terre et à descendre d'un étage supérieur.",
                    "{Interact} abre puertas. Púlsalo dos veces para abrirlas violentamente.\nTambién sirve para subir escaleras, levantar una que esté en el suelo y bajar de un salto de sitios elevados.",
                    "如果大门没有上锁，按 {Interact} 即可打开，连续2次可以瞬间敞开大门。\n也可爬上梯子、放置倒下的梯子，或从2楼、天台等高处下降。",
                    "如果大門沒有上鎖，按 {Interact} 即可打開，連續2次可以瞬間敞開大門。\n也可爬上梯子、放置倒下的梯子，或從2樓、天臺等高處下降。",
                ],
                pic: Pic::Cell(0, 2),
            },
            // 4.3
            Page {
                title: [
                    "Physical Attacks",
                    "Attaques physiques",
                    "Ataques físicos",
                    "柔术攻击",
                    "體術攻擊",
                ],
                text: [
                    "When an enemy is staggering or knocked down, press {Interact} for a physical attack. You can also finish off a dying player with it.",
                    "Lorsqu'une créature est étourdie ou est tombée par terre, {Interact} exécute une attaque physique. Vous pouvez aussi achever un joueur faible.",
                    "Cuando un enemigo esté tambaleándose o sea derribado, pulsa {Interact} para realizar un ataque físico. También podrás acabar con un jugador \"Muriendo\".",
                    "对蹒跚或已倒地的创造物，按 {Interact} 可展开柔术攻击。\n对于垂死状态的对手玩家可使用柔术置其死地。",
                    "對蹣跚或已倒地的異生物，按 {Interact} 可展開體術攻擊。\n對於垂死狀態的對手玩家可使用體術置其死地。",
                ],
                pic: Pic::Cell(4, 2),
            },
            // 4.4
            Page {
                title: [
                    "Escaping Traps",
                    "Échapper aux pièges",
                    "Escapar de trampas",
                    "脱离陷阱",
                    "脫離陷阱",
                ],
                text: [
                    "Caught in a trap? Press {Interact} repeatedly to break free.\nIn a Team match a partner can rescue you too.",
                    "Pris dans un piège\u{a0}? Appuyez rapidement sur {Interact} pour vous libérer.\nEn mode Équipe, un partenaire peut aussi vous sauver.",
                    "¿Has caído en una trampa? Pulsa {Interact} repetidamente para liberarte.\nEn el modo Equipo, un compañero también puede rescatarte.",
                    "落入陷阱时，连续按 {Interact}即可从陷阱脱离。\n团队对战时，同伴也可以救助你。",
                    "落入陷阱時，連續按 {Interact}即可從陷阱脫離。\n團隊對戰時，同伴也可以救助你。",
                ],
                pic: Pic::Cell(1, 3),
            },
        ],
    },
    // 5
    Topic {
        title: [
            "Inventory",
            "Inventaire",
            "Inventario",
            "道具库",
            "道具庫",
        ],
        pages: &[
            // 5.1
            Page {
                title: [
                    "Inventory",
                    "Inventaire",
                    "Inventario",
                    "道具库",
                    "道具庫",
                ],
                text: [
                    "{Inventory} opens and closes it. The match goes on: you can't move, and enemies can attack you.\nSelect an item to equip, use, give, combine or discard it.",
                    "{Inventory} l'ouvre et le ferme. Le match continue\u{a0}: vous ne pouvez plus bouger et vous êtes vulnérable aux attaques.\nChoisissez un objet pour l'équiper, l'utiliser, le donner, le combiner, le jeter.",
                    "{Inventory} lo abre y lo cierra. La partida sigue: no podrás moverte y serás vulnerable a los ataques.\nElige un ítem para equiparlo, usarlo, darlo, combinarlo o descartarlo.",
                    "{Inventory} 打开道具库，再按一次返回。\n此时对战仍在进行，无法操作角色，处于无防备状态。\n选择道具后可装备、使用、递交、组合或舍弃。",
                    "{Inventory} 打開道具庫，再按一次返回。\n此時對戰仍在進行，無法操作角色，處於無防備狀態。\n選擇道具後可裝備、使用、遞交、組合或捨棄。",
                ],
                pic: Pic::Cell(3, 5),
            },
            // 5.2
            Page {
                title: [
                    "Combining Items",
                    "Combiner des objets",
                    "Combinar ítems",
                    "组合道具",
                    "組合道具",
                ],
                text: [
                    "Combine grenades, ammo or herbs to free slots. The Rocket Launcher can't be combined. Not all guns use the same ammo.\nYou can't pick up an item again once you've discarded it.",
                    "Combinez grenades, munitions ou herbes pour libérer de l'espace. Le lance-roquettes ne peut pas être combiné. Les armes utilisent des munitions différentes.\nUn objet jeté est perdu.",
                    "Combina granadas, munición o hierbas para liberar espacio. El lanzacohetes no se puede combinar. Cada arma usa un tipo de munición. No podrás recoger un ítem una vez lo hayas descartado.",
                    "组合手榴弹、弹药或药草可确保道具库的剩余空间。\n火箭筒不能进行组合。\n枪支种类不同，需要的弹药也不同。\n一旦舍弃道具，就无法再次拾获。",
                    "組合手榴彈、彈藥或藥草可確保道具庫的剩餘空間。\n火箭筒不能進行組合。\n槍支種類不同，需要的彈藥也不同。\n一旦捨棄道具，就無法再次拾獲。",
                ],
                pic: Pic::Cell(1, 5),
            },
            // 5.3
            Page {
                title: [
                    "Healing",
                    "Guérison",
                    "Curación",
                    "恢复",
                    "恢復",
                ],
                text: [
                    "{Heal} uses your best healing item at once.\nIt also heals a partner next to you.\nA red herb alone heals nothing: combine it with a green herb.\nYou can't use items while dying.",
                    "{Heal} utilise votre meilleur objet de guérison, aussi pour un partenaire proche.\nUne herbe rouge seule ne guérit pas\u{a0}: combinez-la avec une herbe verte.\nImpossible quand vous êtes en état Faible.",
                    "{Heal} usa tu mejor ítem curativo. También cura a un compañero si está cerca.\nUna hierba roja sola no cura: combínala con una hierba verde.\nNo puedes usar ítems \"Muriendo\".",
                    "{Heal} 立即使用最好的恢复道具，对附近的同伴也同样有效。\n红色药草单独使用没有效果，请与绿色药草组合。\n垂死状态时无法使用道具。",
                    "{Heal} 立即使用最好的恢復道具，對附近的同伴也同樣有效。\n紅色藥草單獨使用沒有效果，請與綠色藥草組合。\n垂死狀態時無法使用道具。",
                ],
                pic: Pic::Cell(4, 5),
            },
            // 5.4
            Page {
                title: [
                    "Action Items",
                    "Objets spéciaux",
                    "Ítems de acción",
                    "应急道具",
                    "應急道具",
                ],
                text: [
                    "Choose Use for their effects. They work on all players. Some last a while, others only at the moment you use them.\nA new one takes the place of an effect that is still active.",
                    "Choisissez \"Utiliser\". Leurs effets touchent tous les joueurs\u{a0}: certains sont temporaires, d'autres immédiats.\nUn nouvel objet remplace l'effet déjà activé.",
                    "Elige \"Usar\". Afectan a todos los jugadores. Algunos efectos duran un tiempo; otros son inmediatos.\nEl ítem usado más recientemente substituye al anterior.",
                    "选择“使用”即可发挥效果，将对所有玩家造成影响。\n有的在一定时间内持续生效，有的仅在使用瞬间生效。\n使用其他应急道具会覆盖原先的效果。",
                    "選擇“使用”即可發揮效果，將對所有玩家造成影響。\n有的在一定時間內持續生效，有的僅在使用瞬間生效。\n使用其他應急道具會覆蓋原先的效果。",
                ],
                pic: Pic::Cell(0, 6),
            },
        ],
    },
    // 6
    Topic {
        title: [
            "Dying",
            "État faible",
            "Muerte",
            "垂死状态",
            "垂死狀態",
        ],
        pages: &[
            // 6.1
            Page {
                title: [
                    "Dying",
                    "État faible",
                    "Muerte",
                    "垂死状态",
                    "垂死狀態",
                ],
                text: [
                    "When your life gauge runs out, you start dying: you walk very slowly and can only use the weapon in hand. The red dying gauge runs out, faster if you get hit.\nThen you die and respawn in the stage.",
                    "Lorsque votre vitalité est à 0, vous marchez très lentement et ne pouvez utiliser que l'arme équipée. La jauge rouge Faible baisse, plus vite si vous êtes touché. À 0, vous réapparaissez.",
                    "Cuando tu barra de vida se acabe, caminarás lentamente y solo podrás usar el arma. La barra roja de muerte se agota, más rápido si te golpean. Después morirás y reaparecerás en el nivel.",
                    "体力为0时，只能缓慢走动和使用已装备武器攻击。\n红色垂死计量槽逐渐减少，受到攻击时将迅速减少。\n为零后死亡，在重生地点重新开始。",
                    "體力為0時，只能緩慢走動與使用已裝備武器攻擊。\n紅色垂死計量槽逐漸減少，受到攻擊時將迅速減少。\n為零後死亡，在重生地點重新開始。",
                ],
                pic: Pic::Cell(2, 3),
            },
            // 6.2
            Page {
                title: [
                    "Recovery",
                    "Rétablissement",
                    "Recuperarse",
                    "从垂死状态恢复",
                    "從垂死狀態恢復",
                ],
                text: [
                    "Free For All: when Heal appears, press {Interact} quickly and repeatedly.\nTeam: a partner must heal you.\nYou recover with a small amount of health.",
                    "Match à mort\u{a0}: lorsque \"Guérir\" s'affiche, appuyez rapidement sur {Interact}.\nÉquipe\u{a0}: un partenaire doit vous guérir.\nVous récupérez un peu de vitalité.",
                    "Solo: cuando aparezca \"Curar\", pulsa {Interact} rápida y repetidamente.\nEquipo: un compañero deberá curarte.\nRecuperarás un poco de salud.",
                    "单人：显示“恢复”动作时，连续按 {Interact} 即可复活。\n团队：由同伴执行“恢复”动作复活。\n复活后仅有少量体力。",
                    "單人：顯示“恢復”動作時，連續按 {Interact} 即可復活。\n團隊：由同伴執行“恢復”動作復活。\n復活後僅有少量體力。",
                ],
                pic: Pic::Cell(3, 3),
            },
            // 6.3
            Page {
                title: [
                    "Dying Gauge",
                    "Jauge Faible",
                    "Barra de muerte",
                    "保持垂死计量槽",
                    "保持垂死計量槽",
                ],
                text: [
                    "When you recover, the gauge doesn't: next time it goes on from where it stopped.\nIt resets if a partner heals you, or if you heal yourself after you revive.",
                    "Même si vous êtes rétabli, votre jauge reste dans l'état où elle est.\nElle se réinitialise si un partenaire vous guérit, ou si vous récupérez de la vitalité après avoir été ravivé.",
                    "Incluso si te recuperas, la barra se mantendrá en el nivel en que estaba.\nLa recuperarás si te cura un compañero o si te curas a ti mismo tras ser revivido.",
                    "即使复活，垂死计量槽仍将保持现状，下次从上一状态开始减少。\n使用同伴的恢复道具复活时，或在复活后使用了恢复道具时，可重设垂死计量槽。",
                    "即使復活，垂死計量槽仍將保持現狀，下次從上一狀態開始減少。\n使用同伴的恢復道具復活時，或在復活後使用了恢復道具時，可重設垂死計量槽。",
                ],
                pic: Pic::Cell(2, 3),
            },
        ],
    },
    // 7
    Topic {
        title: [
            "Local Match",
            "Partie locale",
            "Partida local",
            "本地对战",
            "本地對戰",
        ],
        pages: &[
            // 7.1
            Page {
                title: [
                    "Players",
                    "Joueurs",
                    "Jugadores",
                    "玩家",
                    "玩家",
                ],
                text: [
                    "Choose 2 to 8 players. Up to 4 people can play on this PC, in split-screen: each presses {Join} on a controller to join.\nCOM players fill the rest.",
                    "Choisissez de 2 à 8 joueurs. Jusqu'à 4 personnes peuvent jouer sur ce PC, en écran partagé\u{a0}: chacune appuie sur {Join} sur une manette pour entrer.\nLes joueurs IA complètent la partie.",
                    "Elige de 2 a 8 jugadores. En este PC pueden jugar hasta 4 personas, a pantalla dividida: cada una pulsa {Join} en un mando para unirse. Los jugadores COM completan la partida.",
                    "请选择 2 到 8 名玩家。\n这台电脑最多可供 4 人同时对战（切分画面）：每人按各自的 {Join} 钮加入。\n其余由 COM 加入。",
                    "請選擇 2 到 8 名玩家。\n這台電腦最多可供 4 人同時對戰（切分畫面）：每人按各自的 {Join} 鈕加入。\n其餘由 COM 加入。",
                ],
                pic: Pic::Split,
            },
            // 7.2
            Page {
                title: [
                    "Match Type & Colors",
                    "Type et couleurs",
                    "Tipo y colores",
                    "类型与换色",
                    "類型與換色",
                ],
                text: [
                    "Free For All: everyone for themselves.\nTeam: 2 against 2, 3 against 3 or 4 against 4.\nOn character select, {Color} changes the color of your outfit or your laser sight.",
                    "Match à mort\u{a0}: chacun pour soi.\nÉquipe\u{a0}: 2 contre 2, 3 contre 3 ou 4 contre 4.\nAu choix du personnage, {Color} change la couleur de la tenue ou du laser.",
                    "Solo: todos contra todos.\nEquipo: 2 contra 2, 3 contra 3 o 4 contra 4.\nAl elegir personaje, {Color} cambia el color de tu ropa o de tu láser.",
                    "单人：各自为战。\n团队：2 对 2、3 对 3 或 4 对 4。\n选择角色时，用 {Color} 可为服装或瞄准器换色。",
                    "單人：各自為戰。\n團隊：2 對 2、3 對 3 或 4 對 4。\n選擇角色時，用 {Color} 可為服裝或瞄準器換色。",
                ],
                pic: Pic::Settings,
            },
            // 7.3
            Page {
                title: [
                    "Pause",
                    "Pause",
                    "Pausa",
                    "停止游戏",
                    "停止遊戲",
                ],
                text: [
                    "{Pause} stops the match for everyone.\nThe one who paused or player 1 goes on.\nPlayer 1 can end the match.\nThe controls are on the pause menu ({Controls} on the keyboard).",
                    "{Pause} arrête le match pour tous.\nCelui qui a mis en pause ou le joueur 1 le reprend. Le joueur 1 peut le terminer.\nLes commandes sont dans le menu de pause ({Controls} au clavier).",
                    "{Pause} detiene la partida para todos.\nLa reanuda quien la pausó o el jugador 1.\nEl jugador 1 puede terminarla.\nLos controles están en el menú de pausa ({Controls} en el teclado).",
                    "{Pause} 为所有玩家停止游戏。\n由停止游戏的玩家或玩家 1 恢复对战。\n玩家 1 可以结束对战。\n操作说明在停止游戏的菜单中（{Controls} 键）。",
                    "{Pause} 為所有玩家停止遊戲。\n由停止遊戲的玩家或玩家 1 恢復對戰。\n玩家 1 可以結束對戰。\n操作說明在停止遊戲的選單中（{Controls} 鍵）。",
                ],
                pic: Pic::Pause,
            },
            // 7.4
            Page {
                title: ["Leaderboard", "Classement", "Clasificación", "排行榜", "排行榜"],
                text: [
                    "The mark on the left shows your place.\nHold {Leaderboard} to see everyone's score.\nThe match goes on while you look.",
                    "Votre place est affichée à gauche.\nMaintenez {Leaderboard} pour voir le score de tous.\nLe match continue pendant ce temps.",
                    "La marca de la izquierda indica tu puesto.\nMantén {Leaderboard} para ver la puntuación de todos.\nLa partida sigue mientras miras.",
                    "画面左边的标记显示你的名次。\n按住 {Leaderboard} 显示所有玩家的得分。\n对战仍在进行。",
                    "畫面左邊的標記顯示你的名次。\n按住 {Leaderboard} 顯示所有玩家的得分。\n對戰仍在進行。",
                ],
                pic: Pic::Board,
            },
        ],
    },
    // 8
    Topic {
        title: [
            "Your Partner",
            "Votre partenaire",
            "Tu compañero",
            "同伴",
            "同伴",
        ],
        pages: &[
            // 8.1
            Page {
                title: [
                    "Your Partner",
                    "Partenaire",
                    "Tu compañero",
                    "何谓同伴",
                    "何謂同伴",
                ],
                text: [
                    "In a Team match there are 2 teams. The other players on your team are your partners.\nAny points your partners earn are added to the team's total.",
                    "En mode Équipe, il y a 2 équipes. Les autres joueurs de votre équipe sont vos partenaires. Les points obtenus par vos partenaires sont ajoutés au total de l'équipe.",
                    "En el modo Equipo hay 2 equipos. Los otros jugadores de tu equipo son tus compañeros.\nTodos los puntos que tus compañeros logren serán añadidos al total del equipo.",
                    "当对战规则是“团队”时分成2组进行对战。\n此时同一队伍的玩家即为同伴。\n同伴与自己的累积总分为团队总得分。",
                    "當對戰規則是“團隊”時分成2組進行對戰。\n此時同一隊伍的玩家即為同伴。\n同伴與自己的累積總分為團隊總得分。",
                ],
                pic: Pic::Cell(1, 1),
            },
            // 8.2
            Page {
                title: [
                    "Partner's Status",
                    "État du partenaire",
                    "Estado del compañero",
                    "同伴状态",
                    "同伴狀態",
                ],
                text: [
                    "Your partner's health, weapon and ammo are on the left. HELP: caught in a trap.\nDYING: close to death.\nWhen your partner is not on screen, an arrow shows the direction.\nWith several partners: the one who needs help.",
                    "Sa vitalité, son arme et ses munitions sont affichées à gauche. \"AIDE\"\u{a0}: pris dans un piège. \"FAIBLE\"\u{a0}: en train de mourir. S'il n'est pas à l'écran, une flèche indique sa direction.\nAvec plusieurs partenaires\u{a0}: celui qui a besoin d'aide.",
                    "Su vida, arma y munición están a la izquierda. AYUDA: ha caído en una trampa.\nMURIENDO: está en ese estado.\nCuando no aparezca en tu pantalla, una flecha te indicará la dirección.\nCon varios compañeros: el que necesite ayuda.",
                    "画面左方将显示同伴的体力、武器和弹药量。\nHELP：落入陷阱。DYING：垂死状态。\n当同伴处于画面外时，以箭头表示大致所在方向。\n有多名同伴时，优先显示需要救助的同伴。",
                    "畫面左方將顯示同伴的體力、武器和彈藥量。\nHELP：落入陷阱。DYING：垂死狀態。\n當同伴處於畫面外時，以箭頭表示大致所在方向。\n有多名同伴時，優先顯示需要救助的同伴。",
                ],
                pic: Pic::Cell(0, 4),
            },
            // 8.3
            Page {
                title: [
                    "Helping Your Partner",
                    "Aider votre partenaire",
                    "Ayudar a tu compañero",
                    "救助同伴",
                    "救助同伴",
                ],
                text: [
                    "Move next to a partner and press {Interact} to rescue them from a trap, or to heal them when they are dying. If you have a healing item, it is used automatically.",
                    "Près d'un partenaire, {Interact} le sauve d'un piège, ou le guérit s'il est en train de mourir. Si vous possédez un objet de guérison, vous l'utilisez automatiquement.",
                    "Acércate a un compañero y pulsa {Interact} para rescatarlo de una trampa o curarlo si está muriendo. Si tienes un ítem curativo, lo usarás de manera automática.",
                    "靠近落入陷阱或处于垂死状态的同伴，按 {Interact} 即可进行救助或恢复。\n如果持有恢复道具，则将自动使用恢复道具。",
                    "靠近落入陷阱或處於垂死狀態的同伴，按 {Interact} 即可進行救助或恢復。\n如果持有恢復道具，則將自動使用恢復道具。",
                ],
                pic: Pic::Cell(4, 3),
            },
            // 8.4
            Page {
                title: [
                    "Giving Items",
                    "Donner un objet",
                    "Dar ítems",
                    "递交道具",
                    "遞交道具",
                ],
                text: [
                    "Next to a partner, select an item in the inventory and choose Give.\nYou can't give character-specific items, or anything when their inventory is full.",
                    "Près d'un partenaire, choisissez un objet dans l'inventaire, puis \"Donner\".\nImpossible avec un objet spécifique à un personnage, ou si son inventaire est plein.",
                    "Estando cerca de un compañero, elige un ítem en el inventario y luego \"Dar\".\nNo podrás dar ítems específicos del personaje, ni cuando su inventario esté lleno.",
                    "当同伴在附近时，在道具库中选择道具，再选择“递交”。\n但在以下情况下不可递交：角色专用武器，或同伴的道具库已满时。",
                    "當同伴在附近時，在道具庫中選擇道具，再選擇“遞交”。\n但在以下情況下不可遞交：角色專用武器，或同伴的道具庫已滿時。",
                ],
                pic: Pic::Cell(2, 4),
            },
        ],
    },
    // 9
    Topic {
        title: [
            "Time Bonus",
            "Bonus Temps",
            "Bonus de tiempo",
            "时间奖励",
            "時間獎勵",
        ],
        pages: &[
            // 9.1
            Page {
                title: [
                    "Time Bonus",
                    "Bonus Temps",
                    "Bonus de tiempo",
                    "时间奖励",
                    "時間獎勵",
                ],
                text: [
                    "More time for the mission:\n+30 seconds: press {Interact} next to a Time Bonus object.\n+3 seconds: defeat an enemy or a player with a physical attack.",
                    "Prolongez le temps de la mission.\n+30 secondes\u{a0}: {Interact} près d'un objet avec Bonus Temps.\n+3 secondes\u{a0}: éliminez un ennemi ou un joueur avec une attaque physique.",
                    "Extiende el tiempo de la misión.\n+30 segundos: pulsa {Interact} junto a un objeto con Bonus de tiempo.\n+3 segundos: derrota a un enemigo o jugador con un ataque físico.",
                    "可延长任务的剩余时间。\n30秒：靠近时间奖励对象，按 {Interact} 破坏。\n3秒：用柔术击倒创造物或对手玩家。",
                    "可延長任務的剩餘時間。\n30秒：靠近時間獎勵對象，按 {Interact} 破壞。\n3秒：用體術擊倒異生物或對手玩家。",
                ],
                pic: Pic::Cell(3, 4),
            },
        ],
    },
    // 10
    Topic {
        title: [
            "Menace Gauge",
            "Jauge Menace",
            "Barra Menace",
            "魔纳斯计量槽",
            "魔納斯計量槽",
        ],
        pages: &[
            // 10.1
            Page {
                title: [
                    "Menace Gauge",
                    "Jauge Menace",
                    "Barra Menace",
                    "魔纳斯计量槽",
                    "魔納斯計量槽",
                ],
                text: [
                    "The gauge is below your points. It fills up every time you land an attack, faster with powerful attacks. It decreases every time you are hit.",
                    "Elle est affichée sous votre score. Elle augmente à chaque fois que vous infligez des dégâts, plus vite avec des attaques puissantes, et baisse à chaque fois que vous êtes touché.",
                    "Se encuentra debajo de tu puntuación. Se incrementará cada vez que realices un ataque, más rápido con ataques potentes, y disminuirá cada vez que te ataquen.",
                    "位于累计得分下方。\n随着发出攻击的命中而增加，威力越高的攻击越容易储存。\n随着遭受对方的攻击而减少。",
                    "位於累計得分下方。\n隨著發出攻擊的命中而增加，威力越高的攻擊越容易儲存。\n隨著遭受對方的攻擊而減少。",
                ],
                pic: Pic::Cell(4, 4),
            },
            // 10.2
            Page {
                title: [
                    "Menace Creature",
                    "Créature Menace",
                    "Criatura Menace",
                    "魔纳斯创造物",
                    "魔納斯異生物",
                ],
                text: [
                    "When the gauge is full, you get a Menace Bonus and a creature attacks your opponents. If your creature is still there, it gets a power boost and its health is restored.",
                    "Lorsque la jauge est pleine, vous recevez un Bonus Menace et une créature attaque vos adversaires. Si elle est déjà là, elle reçoit un power-up et récupère de la vitalité.",
                    "Al llenar la barra conseguirás un bonus y una criatura atacará a tus enemigos.\nSi tu criatura sigue viva, se hará más fuerte y recuperará su salud.",
                    "满格时将获得魔纳斯奖励，并向对手玩家输送魔纳斯创造物。\n若此时已经输送，则其威力将会增强，体力全部恢复。",
                    "滿格時將獲得魔納斯獎勵，並向對手玩家輸送魔納斯異生物。\n若此時已經輸送，則其威力將會增強，體力全部恢復。",
                ],
                pic: Pic::Cell(4, 4),
            },
        ],
    },
    // 11
    Topic {
        title: [
            "VS Coins",
            "Pièces VS",
            "Monedas VS",
            "VS硬币",
            "VS硬幣",
        ],
        pages: &[
            // 11.1
            Page {
                title: [
                    "VS Coins",
                    "Pièces VS",
                    "Monedas VS",
                    "VS硬币",
                    "VS硬幣",
                ],
                text: [
                    "There is one green coin in the stage.\nDestroy it for extra points, and another appears elsewhere. The more coins are destroyed, by anyone, the more each gives.\nLearn the places in Coin Shoot.",
                    "Il n'y a qu'une seule pièce verte dans le stage. Détruisez-la pour des points\u{a0}: une autre apparaît ailleurs. Plus les joueurs en détruisent, plus elles rapportent.\nEntraînez-vous dans le Tir de pièces.",
                    "Solo hay una moneda verde a la vez en el nivel. Destrúyela para ganar puntos y otra aparecerá en otro lugar. Cuantas más se destruyan entre todos, más puntos dan.\nPractica en Disparamonedas.",
                    "场景中仅设置1个绿色硬币。\n将其破坏后可得分，并会重新出现在其他地方。\n全体玩家破坏的个数越多，得分越高。\n可在“硬币射击”中练习。",
                    "場景中僅設置1個綠色硬幣。\n將其破壞後可得分，並會重新出現在其他地方。\n全體玩家破壞的個數越多，得分越高。\n可在“硬幣射擊”中練習。",
                ],
                pic: Pic::Cell(1, 6),
            },
        ],
    },
    // 12
    Topic {
        title: [
            "Combos",
            "Combo",
            "Combos",
            "连击",
            "連擊",
        ],
        pages: &[
            // 12.1
            Page {
                title: [
                    "Combos",
                    "Combo",
                    "Combos",
                    "连击",
                    "連擊",
                ],
                text: [
                    "Defeat an enemy, then the next one before the Combo Gauge runs out. The longer the combo, the more points. Every hit adds a little to the gauge, every kill fills it.\nIt is gone if you die.",
                    "Éliminez un ennemi, puis le prochain avant que la jauge Combo ne disparaisse. Plus le combo est long, plus il rapporte. Chaque coup augmente la jauge, chaque ennemi éliminé la remplit. Elle disparaît si vous mourez.",
                    "Derriba a un enemigo y al siguiente antes de que la barra de combo desaparezca. Más combos, más puntos. Cada ataque la incrementa un poco y cada enemigo muerto la rellena. Si mueres, desaparecerá.",
                    "在连击计量槽消失之前击倒下一个敌人即为连击。\n连击数越大，奖励得分越高。\n命中时少量恢复，连击时恢复到最大值。\n玩家死亡时归零。",
                    "在連擊計量槽消失之前擊倒下一個敵人即為連擊。\n連擊數越大，獎勵得分越高。\n命中時少量恢復，連擊時恢復到最大值。\n玩家死亡時歸零。",
                ],
                pic: Pic::Cell(2, 6),
            },
            // 12.2
            Page {
                title: [
                    "Team Combos",
                    "Combo en équipe",
                    "Combos de equipo",
                    "团队战的连击",
                    "團隊戰的連擊",
                ],
                text: [
                    "In a Team match the whole team shares the Combo Gauge and the combo.\nIf you or a partner dies, the gauge disappears.",
                    "En mode Équipe, la jauge Combo est partagée par toute l'équipe.\nSi vous ou un partenaire mourez, la jauge disparaît.",
                    "En el modo Equipo, la barra de combo es compartida por todo el equipo.\nSi muere un jugador del equipo, la barra desaparecerá.",
                    "当对战规则为“团队”时，连击计量槽和连击数与同伴通用。\n自己或任意同伴死亡时，连击计量槽将被强行归零。",
                    "當對戰規則為“團隊”時，連擊計量槽和連擊數與同伴通用。\n自己或任意同伴死亡時，連擊計量槽將被強制歸零。",
                ],
                pic: Pic::Cell(1, 1),
            },
        ],
    },
    // 13
    Topic {
        title: [
            "Bonus Points",
            "Points bonus",
            "Puntos de bonus",
            "奖励得分",
            "獎勵得分",
        ],
        pages: &[
            // 13.1
            Page {
                title: [
                    "Destruction & Lowest Rank",
                    "Destruction et handicap",
                    "Destrucción y rango bajo",
                    "击破奖励与最低分补偿",
                    "擊破獎勵與最低分補償",
                ],
                text: [
                    "Destruction Bonus: for every 10 enemies you defeat. It grows each time. Your partners' don't count.\nLowest Rank Bonus: the player in last place earns more points than normal.",
                    "Bonus Destruction\u{a0}: tous les 10 ennemis éliminés, de plus en plus de points. Ceux de vos partenaires ne comptent pas.\nBonus Handicap\u{a0}: le joueur à la dernière place gagne plus de points.",
                    "Bonus por destrucción: por cada 10 enemigos que derrotes, cada vez mayor. Los de tus compañeros no cuentan.\nBonus por rango bajo: el último jugador gana más puntos de lo normal.",
                    "每击倒10个敌人可获得击破奖励，数量越多，得分越高。\n团队时也与同伴分别计算。\n得分最低的玩家可获得最低分补偿，得分比一般更高。",
                    "每擊倒10個敵人可獲得擊破獎勵，數量越多，得分越高。\n團隊時也與同伴分別計算。\n得分最低的玩家可獲得最低分補償，得分比一般更高。",
                ],
                pic: Pic::Cell(4, 2),
            },
            // 13.2
            Page {
                title: [
                    "Weak Points",
                    "Point faible",
                    "Impacto en punto débil",
                    "薄弱点攻击",
                    "弱點攻擊",
                ],
                text: [
                    "Hits on a weak point of an enemy or a player do more damage and earn more points.\nThey can also become critical hits, with even more damage. The chance depends on the weapon.",
                    "Toucher le point faible d'un ennemi ou d'un joueur inflige plus de dégâts et rapporte plus de points. L'attaque peut devenir critique, avec encore plus de dégâts. Les chances dépendent de l'arme.",
                    "Los ataques en puntos débiles de enemigos o jugadores causan más daños y dan más puntos. También pueden ser impactos críticos, con aún más daños. La probabilidad depende del arma.",
                    "攻击创造物和对手玩家的弱点，杀伤力和得分更高。\n还有一定的几率成为致命攻击，具有更大的杀伤力。\n几率根据武器性能有所区别。",
                    "攻擊異生物和對手玩家的弱點，殺傷力和得分更高。\n還有一定的機率成為致命攻擊，具有更大的殺傷力。\n機率根據武器性能有所區別。",
                ],
                pic: Pic::Cell(3, 6),
            },
            // 13.3
            Page {
                title: [
                    "Stealth Hits",
                    "Attaque furtive",
                    "Impactos sigilosos",
                    "隐形攻击",
                    "隱形攻擊",
                ],
                text: [
                    "Attack a player from outside their field of vision: a stealth hit earns you more points. It can be combined with a weak point hit.",
                    "Si vous attaquez un joueur par surprise, vous exécutez une attaque furtive qui vous rapporte plus de points. Vous pouvez la combiner avec une attaque point faible.",
                    "Si atacas a un jugador estando fuera de su campo de visión, este impacto sigiloso te dará más puntos. Podrás combinarlo con impactos en puntos débiles.",
                    "在对手玩家的视线外进行攻击，攻击命中时即为隐形攻击，得分更高。\n隐形攻击可与薄弱点攻击组合使用。",
                    "在對手玩家的視線外進行攻擊，攻擊命中時即為隱形攻擊，得分更高。\n隱形攻擊可與弱點攻擊組合使用。",
                ],
                pic: Pic::Cell(4, 6),
            },
            // 13.4
            Page {
                title: [
                    "Revenge & Avenge",
                    "Revanche et Vengeance",
                    "Venganza",
                    "复仇与报仇",
                    "復仇與報仇",
                ],
                text: [
                    "Revenge: bonus points for defeating the player who killed you.\nAvenge: the same for the player who killed a partner in a Team match.\nIf it is both, it counts as revenge.",
                    "Revanche\u{a0}: éliminez le joueur qui vous a tué pour obtenir des points bonus.\nVengeance\u{a0}: éliminez celui qui a tué un partenaire en mode Équipe.\nLa revanche est prioritaire.",
                    "Ganarás puntos de bonus por vencer al jugador que te haya matado, o al que haya matado a un compañero en el modo Equipo.\nSi es el mismo, cuenta como tu propia venganza.",
                    "复仇：击倒曾经击倒自己的对手玩家。\n报仇：团队时，击倒曾经击倒同伴的对手玩家。\n都可获得奖励得分。\n两者同时成立时，优先复仇。",
                    "復仇：擊倒曾經擊倒自己的對手玩家。\n報仇：團隊時，擊倒曾經擊倒同伴的對手玩家。\n都可獲得獎勵得分。\n兩者同時成立時，以復仇優先。",
                ],
                pic: Pic::Revenge,
            },
        ],
    },
];
