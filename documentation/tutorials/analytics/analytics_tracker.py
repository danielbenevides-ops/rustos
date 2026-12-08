#!/usr/bin/env python3
"""
Analytics Tracker for RustOS Tutorials
=======================================
Fetches YouTube Analytics data, generates reports, tracks custom events,
and provides insights for content optimization.
"""

import json
import os
import sys
import time
from datetime import datetime, timedelta
from pathlib import Path
from typing import Dict, List, Any, Optional
from dataclasses import dataclass, asdict
import yaml
import pandas as pd
from googleapiclient.discovery import build
from googleapiclient.errors import HttpError
from google.oauth2.credentials import Credentials
from google.auth.transport.requests import Request
import pickle

SCOPES = ["https://www.googleapis.com/auth/yt-analytics.readonly"]

@dataclass
class AnalyticsConfig:
    enabled: bool = True
    metrics: List[str] = None
    dimensions: List[str] = None
    report_frequency: str = "daily"
    output_path: str = ""
    retention_analysis: bool = True
    audience_retention_segments: int = 10
    custom_events: List[str] = None
    webhook_url: Optional[str] = None

    def __post_init__(self):
        if self.metrics is None:
            self.metrics = [
                "views", "estimatedMinutesWatched", "averageViewDuration",
                "subscribersGained", "likes", "comments", "shares",
                "annotationClickThroughRate", "cardClickRate", "endScreenElementClickRate"
            ]
        if self.dimensions is None:
            self.dimensions = ["video", "day", "country", "subscribedStatus", "deviceType"]
        if self.custom_events is None:
            self.custom_events = [
                "tutorial_started", "tutorial_completed", "chapter_skipped",
                "replay_section", "link_clicked", "playlist_followed"
            ]

class YouTubeAnalytics:
    def __init__(self, config: AnalyticsConfig):
        self.config = config
        self.youtube_analytics = None
        self.youtube = None
        self._authenticate()
    
    def _authenticate(self):
        """Authenticate using existing token."""
        token_file = "H:/rustos/documentation/tutorials/config/youtube_token.json"
        
        if os.path.exists(token_file):
            with open(token_file, "rb") as f:
                creds = pickle.load(f)
            
            if creds and creds.valid:
                self.youtube_analytics = build("youtubeAnalytics", "v2", credentials=creds)
                self.youtube = build("youtube", "v3", credentials=creds)
            elif creds and creds.expired and creds.refresh_token:
                creds.refresh(Request())
                self.youtube_analytics = build("youtubeAnalytics", "v2", credentials=creds)
                self.youtube = build("youtube", "v3", credentials=creds)
        
        if not self.youtube_analytics:
            raise RuntimeError("YouTube Analytics authentication required")
    
    def get_video_metrics(self, video_id: str, start_date: str, end_date: str) -> Dict:
        """Get metrics for a specific video."""
        response = self.youtube_analytics.reports().query(
            ids="channel==MINE",
            startDate=start_date,
            endDate=end_date,
            metrics=",".join(self.config.metrics),
            dimensions="day",
            filters=f"video=={video_id}",
            sort="day"
        ).execute()
        
        return self._parse_report(response)
    
    def get_channel_metrics(self, start_date: str, end_date: str) -> Dict:
        """Get aggregate channel metrics."""
        response = self.youtube_analytics.reports().query(
            ids="channel==MINE",
            startDate=start_date,
            endDate=end_date,
            metrics=",".join(self.config.metrics),
            dimensions="day",
            sort="day"
        ).execute()
        
        return self._parse_report(response)
    
    def get_top_videos(self, start_date: str, end_date: str, metric: str = "views", 
                      max_results: int = 10) -> List[Dict]:
        """Get top performing videos by metric."""
        response = self.youtube_analytics.reports().query(
            ids="channel==MINE",
            startDate=start_date,
            endDate=end_date,
            metrics=metric,
            dimensions="video",
            sort=f"-{metric}",
            maxResults=max_results
        ).execute()
        
        videos = []
        if "rows" in response:
            for row in response["rows"]:
                video_id = row[0]
                value = row[1]
                # Get video title
                title = self._get_video_title(video_id)
                videos.append({
                    "video_id": video_id,
                    "title": title,
                    metric: value
                })
        
        return videos
    
    def get_geographic_data(self, start_date: str, end_date: str) -> List[Dict]:
        """Get viewership by country."""
        response = self.youtube_analytics.reports().query(
            ids="channel==MINE",
            startDate=start_date,
            endDate=end_date,
            metrics="views,estimatedMinutesWatched,averageViewDuration",
            dimensions="country",
            sort="-views"
        ).execute()
        
        return self._parse_report(response)
    
    def get_device_data(self, start_date: str, end_date: str) -> List[Dict]:
        """Get viewership by device type."""
        response = self.youtube_analytics.reports().query(
            ids="channel==MINE",
            startDate=start_date,
            endDate=end_date,
            metrics="views,estimatedMinutesWatched",
            dimensions="deviceType",
            sort="-views"
        ).execute()
        
        return self._parse_report(response)
    
    def get_subscriber_data(self, start_date: str, end_date: str) -> List[Dict]:
        """Get subscriber vs non-subscriber metrics."""
        response = self.youtube_analytics.reports().query(
            ids="channel==MINE",
            startDate=start_date,
            endDate=end_date,
            metrics="views,estimatedMinutesWatched,subscribersGained",
            dimensions="subscribedStatus",
            sort="-views"
        ).execute()
        
        return self._parse_report(response)
    
    def get_audience_retention(self, video_id: str) -> Dict:
        """Get audience retention data for a video."""
        # This requires the YouTube Analytics API v2 with audience retention
        # Note: Audience retention is not available via standard API
        # This is a placeholder for when it becomes available
        return {
            "video_id": video_id,
            "retention_data": "Not available via API",
            "segments": self.config.audience_retention_segments
        }
    
    def get_traffic_sources(self, start_date: str, end_date: str) -> List[Dict]:
        """Get traffic sources."""
        response = self.youtube_analytics.reports().query(
            ids="channel==MINE",
            startDate=start_date,
            endDate=end_date,
            metrics="views,estimatedMinutesWatched",
            dimensions="insightTrafficSourceType",
            sort="-views"
        ).execute()
        
        return self._parse_report(response)
    
    def _get_video_title(self, video_id: str) -> str:
        """Get video title from YouTube Data API."""
        try:
            response = self.youtube.videos().list(
                part="snippet",
                id=video_id
            ).execute()
            
            if response["items"]:
                return response["items"][0]["snippet"]["title"]
        except:
            pass
        return video_id
    
    def _parse_report(self, response: Dict) -> Dict:
        """Parse API response into structured format."""
        if "rows" not in response:
            return {"headers": response.get("columnHeaders", []), "rows": []}
        
        headers = [h["name"] for h in response.get("columnHeaders", [])]
        rows = []
        
        for row in response["rows"]:
            rows.append(dict(zip(headers, row)))
        
        return {"headers": headers, "rows": rows}

class AnalyticsTracker:
    def __init__(self, config_path: str = None):
        self.config = self._load_config(config_path)
        self.analytics = YouTubeAnalytics(self.config)
        self.output_dir = Path(self.config.output_path)
        self.output_dir.mkdir(parents=True, exist_ok=True)
    
    def _load_config(self, config_path: str) -> AnalyticsConfig:
        if config_path is None:
            config_path = "H:/rustos/documentation/tutorials/config/pipeline.yaml"
        with open(config_path) as f:
            pipeline = yaml.safe_load(f)
        analytics_config = pipeline["analytics"]
        return AnalyticsConfig(
            enabled=analytics_config.get("enabled", True),
            metrics=analytics_config.get("metrics", []),
            dimensions=analytics_config.get("dimensions", []),
            report_frequency=analytics_config.get("report_frequency", "daily"),
            output_path=analytics_config.get("output_path", "H:/rustos/documentation/tutorials/output/analytics"),
            retention_analysis=analytics_config.get("retention_analysis", True),
            audience_retention_segments=analytics_config.get("audience_retention_segments", 10),
            custom_events=analytics_config.get("custom_tracking", {}).get("events", []),
            webhook_url=analytics_config.get("custom_tracking", {}).get("webhook_url")
        )
    
    def generate_daily_report(self, date: str = None) -> str:
        """Generate daily analytics report."""
        if date is None:
            date = (datetime.now() - timedelta(days=1)).strftime("%Y-%m-%d")
        
        report = {
            "date": date,
            "generated_at": datetime.now().isoformat(),
            "channel_metrics": self.analytics.get_channel_metrics(date, date),
            "top_videos": self.analytics.get_top_videos(date, date, "views", 10),
            "geographic": self.analytics.get_geographic_data(date, date),
            "devices": self.analytics.get_device_data(date, date),
            "subscribers": self.analytics.get_subscriber_data(date, date),
            "traffic_sources": self.analytics.get_traffic_sources(date, date)
        }
        
        # Save JSON
        output_file = self.output_dir / f"daily_{date}.json"
        with open(output_file, "w") as f:
            json.dump(report, f, indent=2)
        
        # Save CSV summary
        self._save_csv_summary(report, date)
        
        print(f"Daily report saved: {output_file}")
        return str(output_file)
    
    def generate_weekly_report(self, end_date: str = None) -> str:
        """Generate weekly analytics report."""
        if end_date is None:
            end_date = (datetime.now() - timedelta(days=1)).strftime("%Y-%m-%d")
        
        start_date = (datetime.strptime(end_date, "%Y-%m-%d") - timedelta(days=6)).strftime("%Y-%m-%d")
        
        report = {
            "period": f"{start_date} to {end_date}",
            "generated_at": datetime.now().isoformat(),
            "channel_metrics": self.analytics.get_channel_metrics(start_date, end_date),
            "top_videos": self.analytics.get_top_videos(start_date, end_date, "views", 20),
            "geographic": self.analytics.get_geographic_data(start_date, end_date),
            "devices": self.analytics.get_device_data(start_date, end_date),
            "subscribers": self.analytics.get_subscriber_data(start_date, end_date),
            "traffic_sources": self.analytics.get_traffic_sources(start_date, end_date)
        }
        
        output_file = self.output_dir / f"weekly_{start_date}_to_{end_date}.json"
        with open(output_file, "w") as f:
            json.dump(report, f, indent=2)
        
        self._save_csv_summary(report, f"weekly_{start_date}_to_{end_date}")
        
        print(f"Weekly report saved: {output_file}")
        return str(output_file)
    
    def generate_video_report(self, video_id: str, days: int = 30) -> str:
        """Generate detailed report for a specific video."""
        end_date = datetime.now().strftime("%Y-%m-%d")
        start_date = (datetime.now() - timedelta(days=days)).strftime("%Y-%m-%d")
        
        report = {
            "video_id": video_id,
            "period": f"{start_date} to {end_date}",
            "generated_at": datetime.now().isoformat(),
            "metrics": self.analytics.get_video_metrics(video_id, start_date, end_date),
            "retention": self.analytics.get_audience_retention(video_id)
        }
        
        output_file = self.output_dir / f"video_{video_id}_{start_date}_to_{end_date}.json"
        with open(output_file, "w") as f:
            json.dump(report, f, indent=2)
        
        print(f"Video report saved: {output_file}")
        return str(output_file)
    
    def _save_csv_summary(self, report: Dict, prefix: str):
        """Save CSV summaries for easy analysis."""
        # Channel metrics over time
        if "channel_metrics" in report and "rows" in report["channel_metrics"]:
            df = pd.DataFrame(report["channel_metrics"]["rows"])
            df.to_csv(self.output_dir / f"{prefix}_channel_metrics.csv", index=False)
        
        # Top videos
        if "top_videos" in report:
            df = pd.DataFrame(report["top_videos"])
            df.to_csv(self.output_dir / f"{prefix}_top_videos.csv", index=False)
        
        # Geographic
        if "geographic" in report and "rows" in report["geographic"]:
            df = pd.DataFrame(report["geographic"]["rows"])
            df.to_csv(self.output_dir / f"{prefix}_geographic.csv", index=False)
    
    def track_custom_event(self, event_type: str, data: Dict):
        """Track custom event (for webhook or local logging)."""
        event = {
            "event_type": event_type,
            "timestamp": datetime.now(timezone.utc).isoformat(),
            "data": data
        }
        
        # Log locally
        events_file = self.output_dir / "custom_events.jsonl"
        with open(events_file, "a") as f:
            f.write(json.dumps(event) + "\n")
        
        # Send webhook if configured
        if self.config.webhook_url:
            self._send_webhook(event)
    
    def _send_webhook(self, event: Dict):
        """Send event to webhook."""
        import requests
        try:
            requests.post(self.config.webhook_url, json=event, timeout=5)
        except:
            pass  # Silently fail
    
    def generate_insights_report(self) -> str:
        """Generate actionable insights report."""
        # Get last 30 days
        end_date = datetime.now().strftime("%Y-%m-%d")
        start_date = (datetime.now() - timedelta(days=30)).strftime("%Y-%m-%d")
        
        top_videos = self.analytics.get_top_videos(start_date, end_date, "views", 20)
        geo_data = self.analytics.get_geographic_data(start_date, end_date)
        device_data = self.analytics.get_device_data(start_date, end_date)
        sub_data = self.analytics.get_subscriber_data(start_date, end_date)
        
        insights = {
            "period": f"{start_date} to {end_date}",
            "generated_at": datetime.now().isoformat(),
            "key_findings": [],
            "recommendations": [],
            "top_performing": top_videos[:5],
            "geographic_insights": self._analyze_geographic(geo_data),
            "device_insights": self._analyze_devices(device_data),
            "subscriber_insights": self._analyze_subscribers(sub_data)
        }
        
        # Generate insights
        if top_videos:
            top = top_videos[0]
            insights["key_findings"].append(
                f"Top video: '{top['title']}' with {top['views']:,} views"
            )
        
        # Recommendations
        insights["recommendations"] = [
            "Create more content similar to top-performing videos",
            "Optimize thumbnails for videos with low CTR",
            "Add end screens to drive playlist engagement",
            "Consider translations for top geographic regions",
            "Optimize for mobile if mobile viewership > 50%"
        ]
        
        output_file = self.output_dir / f"insights_{start_date}_to_{end_date}.json"
        with open(output_file, "w") as f:
            json.dump(insights, f, indent=2)
        
        print(f"Insights report saved: {output_file}")
        return str(output_file)
    
    def _analyze_geographic(self, data: Dict) -> Dict:
        if "rows" not in data:
            return {}
        
        rows = data["rows"]
        if not rows:
            return {}
        
        total_views = sum(r.get("views", 0) for r in rows)
        top_countries = rows[:5]
        
        return {
            "total_countries": len(rows),
            "top_5_countries": [
                {"country": r.get("country"), "views": r.get("views"), "pct": r.get("views", 0)/total_views*100}
                for r in top_countries
            ],
            "international_pct": sum(r.get("views", 0) for r in rows if r.get("country") != "US") / total_views * 100 if total_views > 0 else 0
        }
    
    def _analyze_devices(self, data: Dict) -> Dict:
        if "rows" not in data:
            return {}
        
        rows = data["rows"]
        total_views = sum(r.get("views", 0) for r in rows)
        
        return {
            "device_breakdown": [
                {"device": r.get("deviceType"), "views": r.get("views"), "pct": r.get("views", 0)/total_views*100}
                for r in rows
            ],
            "mobile_pct": sum(r.get("views", 0) for r in rows if "mobile" in r.get("deviceType", "").lower()) / total_views * 100 if total_views > 0 else 0
        }
    
    def _analyze_subscribers(self, data: Dict) -> Dict:
        if "rows" not in data:
            return {}
        
        rows = data["rows"]
        total_views = sum(r.get("views", 0) for r in rows)
        
        sub_views = sum(r.get("views", 0) for r in rows if r.get("subscribedStatus") == "SUBSCRIBED")
        
        return {
            "subscriber_view_pct": sub_views / total_views * 100 if total_views > 0 else 0,
            "breakdown": [
                {"status": r.get("subscribedStatus"), "views": r.get("views"), "pct": r.get("views", 0)/total_views*100}
                for r in rows
            ]
        }

def create_analytics_dashboard_spec(output_path: str):
    """Create specification for analytics dashboard."""
    spec = {
        "dashboard_pages": [
            {
                "name": "Overview",
                "widgets": [
                    {"type": "metric_card", "title": "Total Views (30d)", "metric": "views", "period": "30d"},
                    {"type": "metric_card", "title": "Watch Time (30d)", "metric": "estimatedMinutesWatched", "period": "30d"},
                    {"type": "metric_card", "title": "Avg View Duration", "metric": "averageViewDuration", "period": "30d"},
                    {"type": "metric_card", "title": "Subscribers Gained", "metric": "subscribersGained", "period": "30d"},
                    {"type": "line_chart", "title": "Daily Views", "metrics": ["views"], "dimension": "day", "period": "30d"},
                    {"type": "line_chart", "title": "Daily Watch Time", "metrics": ["estimatedMinutesWatched"], "dimension": "day", "period": "30d"}
                ]
            },
            {
                "name": "Content Performance",
                "widgets": [
                    {"type": "table", "title": "Top Videos", "metrics": ["views", "estimatedMinutesWatched", "averageViewDuration"], "dimension": "video", "limit": 20},
                    {"type": "bar_chart", "title": "Views by Category", "metrics": ["views"], "dimension": "video", "group_by": "category"},
                    {"type": "scatter_plot", "title": "Views vs Engagement", "x": "views", "y": "likes", "color": "category"}
                ]
            },
            {
                "name": "Audience",
                "widgets": [
                    {"type": "geo_map", "title": "Views by Country", "metric": "views"},
                    {"type": "pie_chart", "title": "Device Types", "metric": "views", "dimension": "deviceType"},
                    {"type": "pie_chart", "title": "Subscriber vs Non-Subscriber", "metric": "views", "dimension": "subscribedStatus"},
                    {"type": "bar_chart", "title": "Traffic Sources", "metric": "views", "dimension": "insightTrafficSourceType"}
                ]
            },
            {
                "name": "Engagement",
                "widgets": [
                    {"type": "line_chart", "title": "Engagement Rate Over Time", "metrics": ["likes", "comments", "shares"], "dimension": "day", "period": "30d"},
                    {"type": "metric_card", "title": "Like Rate", "calculation": "likes/views*100"},
                    {"type": "metric_card", "title": "Comment Rate", "calculation": "comments/views*100"},
                    {"type": "metric_card", "title": "Share Rate", "calculation": "shares/views*100"}
                ]
            }
        ],
        "refresh_interval": "hourly",
        "data_retention": "365 days",
        "alerting": [
            {"name": "Views Drop", "condition": "views < 50% of 7-day average", "severity": "warning"},
            {"name": "New Subscriber Milestone", "condition": "subscribersGained > 100 in day", "severity": "info"},
            {"name": "Video Viral", "condition": "views > 10x channel average", "severity": "info"}
        ]
    }
    
    with open(output_path, "w") as f:
        json.dump(spec, f, indent=2)
    
    print(f"Dashboard spec created at {output_path}")

def main():
    import argparse
    parser = argparse.ArgumentParser(description="YouTube Analytics tracker")
    parser.add_argument("--daily", action="store_true", help="Generate daily report")
    parser.add_argument("--weekly", action="store_true", help="Generate weekly report")
    parser.add_argument("--video", help="Generate report for specific video ID")
    parser.add_argument("--days", type=int, default=30, help="Days for video report")
    parser.add_argument("--insights", action="store_true", help="Generate insights report")
    parser.add_argument("--date", help="Date for report (YYYY-MM-DD)")
    parser.add_argument("--create-dashboard", help="Create dashboard specification")
    parser.add_argument("--track-event", nargs=2, metavar=("EVENT_TYPE", "JSON_DATA"), help="Track custom event")
    args = parser.parse_args()
    
    if args.create_dashboard:
        create_analytics_dashboard_spec(args.create_dashboard)
        return
    
    tracker = AnalyticsTracker()
    
    if args.track_event:
        event_type, json_data = args.track_event
        data = json.loads(json_data)
        tracker.track_custom_event(event_type, data)
        print(f"Tracked event: {event_type}")
        return
    
    if args.daily:
        tracker.generate_daily_report(args.date)
    
    if args.weekly:
        tracker.generate_weekly_report(args.date)
    
    if args.video:
        tracker.generate_video_report(args.video, args.days)
    
    if args.insights:
        tracker.generate_insights_report()
    
    if not any([args.daily, args.weekly, args.video, args.insights, args.track_event]):
        print("No action specified. Use --daily, --weekly, --video, --insights, or --track-event")

if __name__ == "__main__":
    main()