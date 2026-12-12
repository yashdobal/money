# The web page calls these by name through window.AndroidBridge.
-keepattributes JavascriptInterface
-keepclassmembers class com.yashdobal.money.Bridge {
    @android.webkit.JavascriptInterface <methods>;
}

# The engine (libmoney.so) finds these by name.
-keep class com.yashdobal.money.core.Engine { native <methods>; }
