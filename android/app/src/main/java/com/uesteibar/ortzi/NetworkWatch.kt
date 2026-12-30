package com.uesteibar.ortzi

import android.content.Context
import android.net.ConnectivityManager
import android.net.LinkProperties
import android.net.Network
import android.os.Handler
import android.os.Looper

/**
 * Says on the main thread when the phone gets a network, goes to another one or gets another
 * address. It also says so once at each [start], if there is a network.
 */
internal class NetworkWatch(
    context: Context,
    private val onChange: () -> Unit,
) {
    private val system = context.getSystemService(ConnectivityManager::class.java)
    private var callback: ConnectivityManager.NetworkCallback? = null

    fun start() {
        if (callback != null) return
        val next = object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) = onChange()

            override fun onLinkPropertiesChanged(network: Network, properties: LinkProperties) =
                onChange()
        }
        system.registerDefaultNetworkCallback(next, Handler(Looper.getMainLooper()))
        callback = next
    }

    fun stop() {
        callback?.let(system::unregisterNetworkCallback)
        callback = null
    }
}
