# Minecraft Rust — Java Edition no mesmo aplicativo

## Objetivo

Minecraft Rust continua sendo o aplicativo instalado e a tela inicial. A edição Java é aberta como uma atividade interna do mesmo APK. Não é necessário instalar Hyper Launcher, Amethyst ou outro launcher à parte.

O motor Java é baseado na implementação Android de
[Amethyst / PojavLauncher](https://github.com/AngelAuraMC/Amethyst-Android),
fixada no commit
[`9423d6054115767b56de7ed0b83ed18fc1eba3c2`](https://github.com/AngelAuraMC/Amethyst-Android/tree/9423d6054115767b56de7ed0b83ed18fc1eba3c2).
O projeto fornece o launcher Java, a inicialização da JVM, a ponte de superfície Android para GLFW/LWJGL, entrada por toque/teclado/controle e instaladores de loaders e modpacks.

## Como o APK único é montado

1. O pipeline normal compila o jogo e os componentes Android do Starling.
2. O CI baixa a fonte Amethyst na revisão fixada acima.
3. `packaging/android/merge_amethyst.py` reúne no projeto Android do motor as classes, os recursos, os assets e as bibliotecas nativas do Starling.
4. O manifesto é ajustado para que a atividade do Starling seja o único ponto de entrada visível. A atividade do launcher Java continua registrada, mas só é aberta pelo botão de modo Java.
5. O Gradle produz um APK com o identificador `io.github.juanluci.starling.preview`, contendo o Starling e o motor Java.

O processo de inicialização da aplicação também foi separado:
- `:starling_launcher` e `:starling` executam a interface e o jogo Rust sem inicializar o gerenciador Pojav.
- `:java_launcher` e `:java_game` inicializam o ambiente Java apenas quando o modo Java é aberto.
- Processos de diagnóstico e documentos do Starling também evitam a inicialização do launcher Java.

Assim, o Java não inicia sua configuração, o gerenciador de runtimes e os serviços de launcher no primeiro quadro do Starling. Isso reduz o trabalho de inicialização e a memória usada enquanto a pessoa está apenas na interface principal.

## Instalação e uso

A aba de mods/modpacks do Starling abre o launcher Java interno. Dentro dele, a implementação Amethyst/Pojav oferece o gerenciamento de contas, versões, runtimes Java, mod loaders e importação de modpacks. Os arquivos e instâncias Java ficam no armazenamento privado do mesmo pacote Android.

A importação `.mrpack` pelo importador Rust de `java_modpack.rs` ainda não está conectada às instâncias Pojav. Para esta primeira integração, use o importador de modpacks que aparece dentro da tela Java. A transferência automática entre os dois gerenciadores é trabalho pendente.

## Peso do aplicativo e componentes opcionais

O runtime Java não é incluído como um JRE completo no pacote inicial; o launcher Java pode instalar runtimes compatíveis sob demanda. Os arquivos do jogo, bibliotecas do Minecraft, mods e modpacks também são obtidos quando o jogador prepara uma instância.

Esta primeira integração ainda inclui no APK diversas bibliotecas nativas e componentes LWJGL/renderizadores do upstream, porque o motor precisa deles para oferecer compatibilidade com dispositivos e versões variadas. Portanto, o tamanho final ainda precisa ser medido e otimizado. Uma etapa posterior deve mover renderizadores e componentes opcionais para downloads verificados sob demanda, mantendo no pacote base somente o necessário para iniciar o modo Java.

Não se deve remover bibliotecas sem verificar as dependências dos renderizadores e das versões do Minecraft. Os dois conjuntos LWJGL presentes no upstream podem ser usados por versões diferentes do jogo e por mods.

## Compatibilidade e limitações

Amethyst anuncia suporte a uma ampla gama de versões Java e instaladores para Forge e Fabric. Isso não garante que todo modpack funcione em todo celular. Compatibilidade depende da versão exata do Minecraft, loader, runtime Java, arquitetura Android, renderizador e memória disponível.

A compilação do APK integrado não comprova, por si só, que um mod ou modpack foi executado. A aceitação real exige:
- Abrir Minecraft Java a partir do Starling.
- Entrar em um mundo vanilla.
- Instalar e carregar um mod Fabric conhecido.
- Importar um `.mrpack` pequeno e iniciar o mundo.
- Repetir o teste com Forge/NeoForge e em dispositivos com memória reduzida.

Até esses testes serem concluídos em um aparelho Android, não considerar a compatibilidade total nem anunciar o projeto como 100% funcional.

## Licenças

Amethyst é licenciada sob GNU LGPL v3. O texto está em
[`LICENSES/Amethyst-LGPL-3.0.txt`](../LICENSES/Amethyst-LGPL-3.0.txt).
O upstream também inclui componentes com licenças separadas; os avisos e arquivos de licença incluídos precisam ser preservados. Consulte
[`THIRD_PARTY_NOTICES.md`](../THIRD_PARTY_NOTICES.md) e a seção
[Credits & Dependencies](https://github.com/AngelAuraMC/Amethyst-Android/blob/9423d6054115767b56de7ed0b83ed18fc1eba3c2/README.md#credits--dependencies)
da revisão fixada antes de redistribuir builds.
