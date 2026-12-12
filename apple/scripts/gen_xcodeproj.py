#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Generate apple/free.xcodeproj and apple/InLines.xcodeproj.

Both projects build the same SwiftUI sources (apple/Sources, a folder that
Xcode 16+ keeps in sync automatically) for iOS, iPadOS and macOS, and link
the Rust core from apple/Frameworks/InLinesCoreFFI.xcframework. On iOS the app
embeds a File Provider extension (apple/FileProvider) that shows the vaults in
the Files app; apple/Shared is compiled into both. They differ only in their
xcconfig:

* free.xcodeproj    -> Config/Free.xcconfig     (direct install, no App Store)
* InLines.xcodeproj -> Config/AppStore.xcconfig (App Store / TestFlight)

Run from anywhere:  python3 apple/scripts/gen_xcodeproj.py
"""
import hashlib
import os

HERE = os.path.dirname(os.path.abspath(__file__))
APPLE = os.path.dirname(HERE)


def oid(*parts):
    return hashlib.md5("/".join(parts).encode()).hexdigest()[:24].upper()


def project(name, xcconfig, ext_xcconfig, target_name):
    k = lambda *p: oid(name, *p)
    ids = {n: k(n) for n in [
        "project", "main", "products", "config_group", "frameworks_group", "sync",
        "app", "target", "src_phase", "frm_phase", "res_phase",
        "xcfw", "xcfw_build", "xcconfig", "common", "infoplist", "ent_mac", "ent_ios_free",
        "ent_ios_store", "pcl", "tcl", "p_debug", "p_release", "t_debug", "t_release",
        "shared_sync", "fp_sync", "appex", "ext", "ext_src", "ext_frm", "ext_res", "ext_xcfw_build",
        "ext_xcconfig", "ext_info", "ent_fp", "ecl", "e_debug", "e_release", "embed_phase",
        "appex_build", "proxy", "dep",
    ]}
    I = ids
    xc_name = os.path.basename(xcconfig)
    ext_name = os.path.basename(ext_xcconfig)

    project_settings_common = """				ALWAYS_SEARCH_USER_PATHS = NO;
				ASSETCATALOG_COMPILER_GENERATE_SWIFT_ASSET_SYMBOL_EXTENSIONS = YES;
				CLANG_ANALYZER_NONNULL = YES;
				CLANG_ENABLE_MODULES = YES;
				CLANG_ENABLE_OBJC_ARC = YES;
				CLANG_WARN_BOOL_CONVERSION = YES;
				CLANG_WARN_DOCUMENTATION_COMMENTS = YES;
				CLANG_WARN_INFINITE_RECURSION = YES;
				CLANG_WARN_UNREACHABLE_CODE = YES;
				COPY_PHASE_STRIP = NO;
				ENABLE_STRICT_OBJC_MSGSEND = YES;
				ENABLE_USER_SCRIPT_SANDBOXING = YES;
				GCC_NO_COMMON_BLOCKS = YES;
				GCC_WARN_UNINITIALIZED_AUTOS = YES_AGGRESSIVE;
				GCC_WARN_UNUSED_VARIABLE = YES;
				LOCALIZATION_PREFERS_STRING_CATALOGS = YES;
				SWIFT_EMIT_LOC_STRINGS = YES;"""

    return f"""// !$*UTF8*$!
{{
	archiveVersion = 1;
	classes = {{
	}};
	objectVersion = 77;
	objects = {{

/* Begin PBXBuildFile section */
		{I['xcfw_build']} /* InLinesCoreFFI.xcframework in Frameworks */ = {{isa = PBXBuildFile; fileRef = {I['xcfw']} /* InLinesCoreFFI.xcframework */; }};
		{I['ext_xcfw_build']} /* InLinesCoreFFI.xcframework in Frameworks */ = {{isa = PBXBuildFile; fileRef = {I['xcfw']} /* InLinesCoreFFI.xcframework */; }};
		{I['appex_build']} /* InLinesFiles.appex in Embed Foundation Extensions */ = {{isa = PBXBuildFile; fileRef = {I['appex']} /* InLinesFiles.appex */; platformFilter = ios; settings = {{ATTRIBUTES = (RemoveHeadersOnCopy, ); }}; }};
/* End PBXBuildFile section */

/* Begin PBXContainerItemProxy section */
		{I['proxy']} /* PBXContainerItemProxy */ = {{
			isa = PBXContainerItemProxy;
			containerPortal = {I['project']} /* Project object */;
			proxyType = 1;
			remoteGlobalIDString = {I['ext']};
			remoteInfo = InLinesFiles;
		}};
/* End PBXContainerItemProxy section */

/* Begin PBXCopyFilesBuildPhase section */
		{I['embed_phase']} /* Embed Foundation Extensions */ = {{
			isa = PBXCopyFilesBuildPhase;
			buildActionMask = 2147483647;
			dstPath = "";
			dstSubfolderSpec = 13;
			files = (
				{I['appex_build']} /* InLinesFiles.appex in Embed Foundation Extensions */,
			);
			name = "Embed Foundation Extensions";
			runOnlyForDeploymentPostprocessing = 0;
		}};
/* End PBXCopyFilesBuildPhase section */

/* Begin PBXFileReference section */
		{I['app']} /* InLines.app */ = {{isa = PBXFileReference; explicitFileType = wrapper.application; includeInIndex = 0; path = "InLines.app"; sourceTree = BUILT_PRODUCTS_DIR; }};
		{I['xcfw']} /* InLinesCoreFFI.xcframework */ = {{isa = PBXFileReference; lastKnownFileType = wrapper.xcframework; path = InLinesCoreFFI.xcframework; sourceTree = "<group>"; }};
		{I['xcconfig']} /* {xc_name} */ = {{isa = PBXFileReference; lastKnownFileType = text.xcconfig; path = {xc_name}; sourceTree = "<group>"; }};
		{I['common']} /* Common.xcconfig */ = {{isa = PBXFileReference; lastKnownFileType = text.xcconfig; path = Common.xcconfig; sourceTree = "<group>"; }};
		{I['infoplist']} /* Info.plist */ = {{isa = PBXFileReference; lastKnownFileType = text.plist.xml; path = Info.plist; sourceTree = "<group>"; }};
		{I['ent_mac']} /* macOS.entitlements */ = {{isa = PBXFileReference; lastKnownFileType = text.plist.entitlements; path = macOS.entitlements; sourceTree = "<group>"; }};
		{I['ent_ios_free']} /* iOS-Free.entitlements */ = {{isa = PBXFileReference; lastKnownFileType = text.plist.entitlements; path = "iOS-Free.entitlements"; sourceTree = "<group>"; }};
		{I['ent_ios_store']} /* iOS-AppStore.entitlements */ = {{isa = PBXFileReference; lastKnownFileType = text.plist.entitlements; path = "iOS-AppStore.entitlements"; sourceTree = "<group>"; }};
		{I['appex']} /* InLinesFiles.appex */ = {{isa = PBXFileReference; explicitFileType = "wrapper.app-extension"; includeInIndex = 0; path = InLinesFiles.appex; sourceTree = BUILT_PRODUCTS_DIR; }};
		{I['ext_xcconfig']} /* {ext_name} */ = {{isa = PBXFileReference; lastKnownFileType = text.xcconfig; path = {ext_name}; sourceTree = "<group>"; }};
		{I['ext_info']} /* FileProvider-Info.plist */ = {{isa = PBXFileReference; lastKnownFileType = text.plist.xml; path = "FileProvider-Info.plist"; sourceTree = "<group>"; }};
		{I['ent_fp']} /* iOS-FileProvider.entitlements */ = {{isa = PBXFileReference; lastKnownFileType = text.plist.entitlements; path = "iOS-FileProvider.entitlements"; sourceTree = "<group>"; }};
/* End PBXFileReference section */

/* Begin PBXFileSystemSynchronizedRootGroup section */
		{I['sync']} /* Sources */ = {{
			isa = PBXFileSystemSynchronizedRootGroup;
			path = Sources;
			sourceTree = "<group>";
		}};
		{I['shared_sync']} /* Shared */ = {{
			isa = PBXFileSystemSynchronizedRootGroup;
			path = Shared;
			sourceTree = "<group>";
		}};
		{I['fp_sync']} /* FileProvider */ = {{
			isa = PBXFileSystemSynchronizedRootGroup;
			path = FileProvider;
			sourceTree = "<group>";
		}};
/* End PBXFileSystemSynchronizedRootGroup section */

/* Begin PBXFrameworksBuildPhase section */
		{I['frm_phase']} /* Frameworks */ = {{
			isa = PBXFrameworksBuildPhase;
			buildActionMask = 2147483647;
			files = (
				{I['xcfw_build']} /* InLinesCoreFFI.xcframework in Frameworks */,
			);
			runOnlyForDeploymentPostprocessing = 0;
		}};
		{I['ext_frm']} /* Frameworks */ = {{
			isa = PBXFrameworksBuildPhase;
			buildActionMask = 2147483647;
			files = (
				{I['ext_xcfw_build']} /* InLinesCoreFFI.xcframework in Frameworks */,
			);
			runOnlyForDeploymentPostprocessing = 0;
		}};
/* End PBXFrameworksBuildPhase section */

/* Begin PBXGroup section */
		{I['main']} = {{
			isa = PBXGroup;
			children = (
				{I['sync']} /* Sources */,
				{I['shared_sync']} /* Shared */,
				{I['fp_sync']} /* FileProvider */,
				{I['config_group']} /* Config */,
				{I['frameworks_group']} /* Frameworks */,
				{I['products']} /* Products */,
			);
			sourceTree = "<group>";
		}};
		{I['products']} /* Products */ = {{
			isa = PBXGroup;
			children = (
				{I['app']} /* InLines.app */,
				{I['appex']} /* InLinesFiles.appex */,
			);
			name = Products;
			sourceTree = "<group>";
		}};
		{I['config_group']} /* Config */ = {{
			isa = PBXGroup;
			children = (
				{I['common']} /* Common.xcconfig */,
				{I['xcconfig']} /* {xc_name} */,
				{I['infoplist']} /* Info.plist */,
				{I['ent_mac']} /* macOS.entitlements */,
				{I['ent_ios_free']} /* iOS-Free.entitlements */,
				{I['ent_ios_store']} /* iOS-AppStore.entitlements */,
				{I['ext_xcconfig']} /* {ext_name} */,
				{I['ext_info']} /* FileProvider-Info.plist */,
				{I['ent_fp']} /* iOS-FileProvider.entitlements */,
			);
			path = Config;
			sourceTree = "<group>";
		}};
		{I['frameworks_group']} /* Frameworks */ = {{
			isa = PBXGroup;
			children = (
				{I['xcfw']} /* InLinesCoreFFI.xcframework */,
			);
			path = Frameworks;
			sourceTree = "<group>";
		}};
/* End PBXGroup section */

/* Begin PBXNativeTarget section */
		{I['target']} /* {target_name} */ = {{
			isa = PBXNativeTarget;
			buildConfigurationList = {I['tcl']} /* Build configuration list for PBXNativeTarget "{target_name}" */;
			buildPhases = (
				{I['src_phase']} /* Sources */,
				{I['frm_phase']} /* Frameworks */,
				{I['res_phase']} /* Resources */,
				{I['embed_phase']} /* Embed Foundation Extensions */,
			);
			buildRules = (
			);
			dependencies = (
				{I['dep']} /* PBXTargetDependency */,
			);
			fileSystemSynchronizedGroups = (
				{I['sync']} /* Sources */,
				{I['shared_sync']} /* Shared */,
			);
			name = "{target_name}";
			packageProductDependencies = (
			);
			productName = "InLines";
			productReference = {I['app']} /* InLines.app */;
			productType = "com.apple.product-type.application";
		}};
		{I['ext']} /* InLinesFiles */ = {{
			isa = PBXNativeTarget;
			buildConfigurationList = {I['ecl']} /* Build configuration list for PBXNativeTarget "InLinesFiles" */;
			buildPhases = (
				{I['ext_src']} /* Sources */,
				{I['ext_frm']} /* Frameworks */,
				{I['ext_res']} /* Resources */,
			);
			buildRules = (
			);
			dependencies = (
			);
			fileSystemSynchronizedGroups = (
				{I['fp_sync']} /* FileProvider */,
				{I['shared_sync']} /* Shared */,
			);
			name = InLinesFiles;
			packageProductDependencies = (
			);
			productName = InLinesFiles;
			productReference = {I['appex']} /* InLinesFiles.appex */;
			productType = "com.apple.product-type.app-extension";
		}};
/* End PBXNativeTarget section */

/* Begin PBXProject section */
		{I['project']} /* Project object */ = {{
			isa = PBXProject;
			attributes = {{
				BuildIndependentTargetsInParallel = 1;
				LastSwiftUpdateCheck = 1600;
				LastUpgradeCheck = 1600;
				TargetAttributes = {{
					{I['target']} = {{
						CreatedOnToolsVersion = 16.0;
					}};
					{I['ext']} = {{
						CreatedOnToolsVersion = 16.0;
					}};
				}};
			}};
			buildConfigurationList = {I['pcl']} /* Build configuration list for PBXProject "{name}" */;
			developmentRegion = en;
			hasScannedForEncodings = 0;
			knownRegions = (
				en,
				Base,
				de,
				es,
				fr,
				it,
				nb,
				nn,
				"pt-BR",
				"pt-PT",
			);
			mainGroup = {I['main']};
			minimizedProjectReferenceProxies = 1;
			preferredProjectObjectVersion = 77;
			productRefGroup = {I['products']} /* Products */;
			projectDirPath = "";
			projectRoot = "";
			targets = (
				{I['target']} /* {target_name} */,
				{I['ext']} /* InLinesFiles */,
			);
		}};
/* End PBXProject section */

/* Begin PBXResourcesBuildPhase section */
		{I['res_phase']} /* Resources */ = {{
			isa = PBXResourcesBuildPhase;
			buildActionMask = 2147483647;
			files = (
			);
			runOnlyForDeploymentPostprocessing = 0;
		}};
		{I['ext_res']} /* Resources */ = {{
			isa = PBXResourcesBuildPhase;
			buildActionMask = 2147483647;
			files = (
			);
			runOnlyForDeploymentPostprocessing = 0;
		}};
/* End PBXResourcesBuildPhase section */

/* Begin PBXSourcesBuildPhase section */
		{I['src_phase']} /* Sources */ = {{
			isa = PBXSourcesBuildPhase;
			buildActionMask = 2147483647;
			files = (
			);
			runOnlyForDeploymentPostprocessing = 0;
		}};
		{I['ext_src']} /* Sources */ = {{
			isa = PBXSourcesBuildPhase;
			buildActionMask = 2147483647;
			files = (
			);
			runOnlyForDeploymentPostprocessing = 0;
		}};
/* End PBXSourcesBuildPhase section */

/* Begin PBXTargetDependency section */
		{I['dep']} /* PBXTargetDependency */ = {{
			isa = PBXTargetDependency;
			platformFilter = ios;
			target = {I['ext']} /* InLinesFiles */;
			targetProxy = {I['proxy']} /* PBXContainerItemProxy */;
		}};
/* End PBXTargetDependency section */

/* Begin XCBuildConfiguration section */
		{I['p_debug']} /* Debug */ = {{
			isa = XCBuildConfiguration;
			buildSettings = {{
{project_settings_common}
				DEBUG_INFORMATION_FORMAT = dwarf;
				ENABLE_TESTABILITY = YES;
				GCC_OPTIMIZATION_LEVEL = 0;
				ONLY_ACTIVE_ARCH = YES;
				SWIFT_ACTIVE_COMPILATION_CONDITIONS = "DEBUG $(inherited)";
				SWIFT_OPTIMIZATION_LEVEL = "-Onone";
			}};
			name = Debug;
		}};
		{I['p_release']} /* Release */ = {{
			isa = XCBuildConfiguration;
			buildSettings = {{
{project_settings_common}
				DEBUG_INFORMATION_FORMAT = "dwarf-with-dsym";
				ENABLE_NS_ASSERTIONS = NO;
				SWIFT_COMPILATION_MODE = wholemodule;
				VALIDATE_PRODUCT = YES;
			}};
			name = Release;
		}};
		{I['t_debug']} /* Debug */ = {{
			isa = XCBuildConfiguration;
			baseConfigurationReference = {I['xcconfig']} /* {xc_name} */;
			buildSettings = {{
			}};
			name = Debug;
		}};
		{I['t_release']} /* Release */ = {{
			isa = XCBuildConfiguration;
			baseConfigurationReference = {I['xcconfig']} /* {xc_name} */;
			buildSettings = {{
			}};
			name = Release;
		}};
		{I['e_debug']} /* Debug */ = {{
			isa = XCBuildConfiguration;
			baseConfigurationReference = {I['ext_xcconfig']} /* {ext_name} */;
			buildSettings = {{
			}};
			name = Debug;
		}};
		{I['e_release']} /* Release */ = {{
			isa = XCBuildConfiguration;
			baseConfigurationReference = {I['ext_xcconfig']} /* {ext_name} */;
			buildSettings = {{
			}};
			name = Release;
		}};
/* End XCBuildConfiguration section */

/* Begin XCConfigurationList section */
		{I['pcl']} /* Build configuration list for PBXProject "{name}" */ = {{
			isa = XCConfigurationList;
			buildConfigurations = (
				{I['p_debug']} /* Debug */,
				{I['p_release']} /* Release */,
			);
			defaultConfigurationIsVisible = 0;
			defaultConfigurationName = Release;
		}};
		{I['tcl']} /* Build configuration list for PBXNativeTarget "{target_name}" */ = {{
			isa = XCConfigurationList;
			buildConfigurations = (
				{I['t_debug']} /* Debug */,
				{I['t_release']} /* Release */,
			);
			defaultConfigurationIsVisible = 0;
			defaultConfigurationName = Release;
		}};
		{I['ecl']} /* Build configuration list for PBXNativeTarget "InLinesFiles" */ = {{
			isa = XCConfigurationList;
			buildConfigurations = (
				{I['e_debug']} /* Debug */,
				{I['e_release']} /* Release */,
			);
			defaultConfigurationIsVisible = 0;
			defaultConfigurationName = Release;
		}};
/* End XCConfigurationList section */
	}};
	rootObject = {I['project']} /* Project object */;
}}
""", I


SCHEME = """<?xml version="1.0" encoding="UTF-8"?>
<Scheme LastUpgradeVersion = "1600" version = "1.7">
   <BuildAction parallelizeBuildables = "YES" buildImplicitDependencies = "YES">
      <BuildActionEntries>
         <BuildActionEntry buildForTesting = "YES" buildForRunning = "YES" buildForProfiling = "YES" buildForArchiving = "YES" buildForAnalyzing = "YES">
            <BuildableReference BuildableIdentifier = "primary" BlueprintIdentifier = "{target}" BuildableName = "InLines.app" BlueprintName = "{target_name}" ReferencedContainer = "container:{proj}">
            </BuildableReference>
         </BuildActionEntry>
      </BuildActionEntries>
   </BuildAction>
   <LaunchAction buildConfiguration = "Debug" selectedDebuggerIdentifier = "Xcode.DebuggerFoundation.Debugger.LLDB" selectedLauncherIdentifier = "Xcode.DebuggerFoundation.Launcher.LLDB" launchStyle = "0" useCustomWorkingDirectory = "NO" ignoresPersistentStateOnLaunch = "NO" debugDocumentVersioning = "YES" debugServiceExtension = "internal" allowLocationSimulation = "YES">
      <BuildableProductRunnable runnableDebuggingMode = "0">
         <BuildableReference BuildableIdentifier = "primary" BlueprintIdentifier = "{target}" BuildableName = "InLines.app" BlueprintName = "{target_name}" ReferencedContainer = "container:{proj}">
         </BuildableReference>
      </BuildableProductRunnable>
   </LaunchAction>
   <ProfileAction buildConfiguration = "Release" shouldUseLaunchSchemeArgsEnv = "YES" savedToolIdentifier = "" useCustomWorkingDirectory = "NO" debugDocumentVersioning = "YES">
   </ProfileAction>
   <AnalyzeAction buildConfiguration = "Debug">
   </AnalyzeAction>
   <ArchiveAction buildConfiguration = "Release" revealArchiveInOrganizer = "YES">
   </ArchiveAction>
</Scheme>
"""

WORKSPACE = """<?xml version="1.0" encoding="UTF-8"?>
<Workspace
   version = "1.0">
   <FileRef
      location = "self:">
   </FileRef>
</Workspace>
"""


def write(proj, xcconfig, ext_xcconfig, target_name):
    text, ids = project(proj.replace(".xcodeproj", ""), xcconfig, ext_xcconfig, target_name)
    base = os.path.join(APPLE, proj)
    os.makedirs(os.path.join(base, "project.xcworkspace"), exist_ok=True)
    os.makedirs(os.path.join(base, "xcshareddata", "xcschemes"), exist_ok=True)
    with open(os.path.join(base, "project.pbxproj"), "w") as f:
        f.write(text)
    with open(os.path.join(base, "project.xcworkspace", "contents.xcworkspacedata"), "w") as f:
        f.write(WORKSPACE)
    with open(os.path.join(base, "xcshareddata", "xcschemes", f"{target_name}.xcscheme"), "w") as f:
        f.write(SCHEME.format(target=ids["target"], target_name=target_name, proj=proj))
    print("wrote", base)


if __name__ == "__main__":
    write("free.xcodeproj", "Config/Free.xcconfig", "Config/FileProvider-Free.xcconfig", "InLines Free")
    write("InLines.xcodeproj", "Config/AppStore.xcconfig", "Config/FileProvider-AppStore.xcconfig", "InLines")
